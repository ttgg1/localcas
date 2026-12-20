use std::path::PathBuf;

use crate::app::typst::{TypstManager, TypstOutcome, TypstStatus};
use crate::formulas::{
    self, formula_insert_input, search_formulas, validate_formula, Formula, FormulaFilter,
    FormulaStore, FormulaVariable, ValidationError, LEVELS,
};
use crate::help::examples::{self, ExampleCategory, ExampleEntry};
use crate::render::{display_size, MathRenderer, MathStyle, MathTextureState};

const FORMULA_TYPST_ID: u64 = 1;
const TYPST_CONVERTING_STATUS: &str = "Converting formula to Typst…";
const EXAMPLE_ROW_HEIGHT: f32 = 96.0;
const FORMULA_ROW_HEIGHT: f32 = 52.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BrowserTab {
    #[default]
    Examples,
    Formulas,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BrowserAction {
    pub load_input: Option<String>,
    pub close: bool,
}

/// Action produced by clicking an example row: load its input and close.
pub fn load_example_action(entry: &ExampleEntry) -> BrowserAction {
    BrowserAction {
        load_input: Some(entry.input.to_string()),
        close: true,
    }
}

/// Action produced by Insert for a formula: load the friendly example or
/// `sage: <equivalent>` input and close; disabled (empty action) otherwise.
pub fn insert_formula_action(formula: &Formula) -> BrowserAction {
    match formula_insert_input(formula) {
        Some(input) => BrowserAction {
            load_input: Some(input),
            close: true,
        },
        None => BrowserAction::default(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormulaEditor {
    pub editing_id: Option<String>,
    pub title: String,
    pub subject: String,
    pub topic: String,
    pub tags: String,
    pub level: String,
    pub latex: String,
    pub description: String,
    pub variables: Vec<FormulaVariable>,
    pub assumptions: String,
    pub notes: String,
    pub alternate_forms: String,
    pub constants: String,
    pub friendly_example: String,
    pub sage_equivalent: String,
    pub errors: Vec<ValidationError>,
    pub latex_check: Option<(String, Result<(), String>)>,
}

fn split_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

fn split_tags(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .map(str::to_string)
        .collect()
}

impl FormulaEditor {
    pub fn new(subject: String, topic: String) -> Self {
        Self {
            editing_id: None,
            title: String::new(),
            subject,
            topic,
            tags: String::new(),
            level: "Introductory".to_string(),
            latex: String::new(),
            description: String::new(),
            variables: Vec::new(),
            assumptions: String::new(),
            notes: String::new(),
            alternate_forms: String::new(),
            constants: String::new(),
            friendly_example: String::new(),
            sage_equivalent: String::new(),
            errors: Vec::new(),
            latex_check: None,
        }
    }

    pub fn from_formula(formula: &Formula) -> Self {
        Self {
            editing_id: Some(formula.id.clone()),
            title: formula.title.clone(),
            subject: formula.subject.clone(),
            topic: formula.topic.clone(),
            tags: formula.tags.join(", "),
            level: if formula.level.trim().is_empty() {
                "Introductory".to_string()
            } else {
                formula.level.clone()
            },
            latex: formula.latex.clone(),
            description: formula.description.clone(),
            variables: formula.variables.clone(),
            assumptions: formula.assumptions.join("\n"),
            notes: formula.notes.join("\n"),
            alternate_forms: formula.alternate_forms.join("\n"),
            constants: formula.constants.join("\n"),
            friendly_example: formula.friendly_example.clone().unwrap_or_default(),
            sage_equivalent: formula.sage_equivalent.clone().unwrap_or_default(),
            errors: Vec::new(),
            latex_check: None,
        }
    }

    pub fn to_formula(&self) -> Formula {
        let variables: Vec<FormulaVariable> = self
            .variables
            .iter()
            .filter(|var| {
                !var.symbol.trim().is_empty()
                    || !var.meaning.trim().is_empty()
                    || !var.units.trim().is_empty()
            })
            .map(|var| FormulaVariable {
                symbol: var.symbol.trim().to_string(),
                meaning: var.meaning.trim().to_string(),
                units: var.units.trim().to_string(),
            })
            .collect();
        let friendly_example = self.friendly_example.trim();
        let sage_equivalent = self.sage_equivalent.trim();
        Formula {
            id: self.editing_id.clone().unwrap_or_default(),
            title: self.title.trim().to_string(),
            subject: self.subject.trim().to_string(),
            topic: self.topic.trim().to_string(),
            tags: split_tags(&self.tags),
            level: if self.level.trim().is_empty() {
                "Introductory".to_string()
            } else {
                self.level.trim().to_string()
            },
            latex: self.latex.trim().to_string(),
            description: self.description.trim().to_string(),
            variables,
            assumptions: split_lines(&self.assumptions),
            notes: split_lines(&self.notes),
            alternate_forms: split_lines(&self.alternate_forms),
            constants: split_lines(&self.constants),
            friendly_example: (!friendly_example.is_empty()).then(|| friendly_example.to_string()),
            sage_equivalent: (!sage_equivalent.is_empty()).then(|| sage_equivalent.to_string()),
        }
    }

    pub fn validate(&self) -> Vec<ValidationError> {
        validate_formula(&self.to_formula())
    }

    pub fn refresh_latex_check(&mut self) {
        let stale = self
            .latex_check
            .as_ref()
            .is_none_or(|(text, _)| *text != self.latex);
        if stale {
            let result = if self.latex.trim().is_empty() {
                Err("LaTeX formula is required.".to_string())
            } else {
                crate::render::validate_latex(&self.latex)
                    .map_err(|error| format!("LaTeX formula is not valid: {error}"))
            };
            self.latex_check = Some((self.latex.clone(), result));
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FormulaCacheKey {
    query: String,
    subject: Option<String>,
    topic: Option<String>,
    level: Option<String>,
    favorites_only: bool,
    revision: u64,
}

pub struct BrowserState {
    pub open: bool,
    pub tab: BrowserTab,
    pub example_query: String,
    pub example_category: Option<ExampleCategory>,
    pub formula_query: String,
    pub subject_filter: Option<String>,
    pub topic_filter: Option<String>,
    pub level_filter: Option<String>,
    pub favorites_only: bool,
    pub selected_formula_id: Option<String>,
    pub editor: Option<FormulaEditor>,
    pub store: FormulaStore,
    pub config_dir: PathBuf,
    pub typst: TypstManager,
    pub status_message: Option<String>,
    example_entries: Vec<usize>,
    example_cache_key: Option<(String, Option<ExampleCategory>)>,
    formula_entries: Vec<String>,
    formula_cache_key: Option<FormulaCacheKey>,
    store_revision: u64,
}

impl BrowserState {
    pub fn new(config_dir: PathBuf) -> Self {
        let store = FormulaStore::load(&config_dir);
        Self {
            open: false,
            tab: BrowserTab::Examples,
            example_query: String::new(),
            example_category: None,
            formula_query: String::new(),
            subject_filter: None,
            topic_filter: None,
            level_filter: None,
            favorites_only: false,
            selected_formula_id: None,
            editor: None,
            store,
            config_dir,
            typst: TypstManager::new(),
            status_message: None,
            example_entries: Vec::new(),
            example_cache_key: None,
            formula_entries: Vec::new(),
            formula_cache_key: None,
            store_revision: 0,
        }
    }

    pub fn open_examples(&mut self) {
        self.open = true;
        self.tab = BrowserTab::Examples;
    }

    pub fn open_formulas(&mut self) {
        self.open = true;
        self.tab = BrowserTab::Formulas;
    }

    pub fn set_pandoc(&mut self, pandoc: Option<String>) {
        self.typst.set_pandoc(pandoc);
    }

    fn all_formula_refs(&self) -> Vec<&Formula> {
        let mut all: Vec<&Formula> = formulas::builtin_formulas().iter().collect();
        all.extend(self.store.custom.iter());
        all
    }

    pub fn lookup_formula(&self, id: &str) -> Option<&Formula> {
        self.store.find(id)
    }

    pub fn is_custom(&self, id: &str) -> bool {
        self.store.is_custom(id)
    }

    fn refresh_example_cache(&mut self) {
        let key = (self.example_query.clone(), self.example_category);
        if self.example_cache_key.as_ref() == Some(&key) {
            return;
        }
        let all = examples::all_examples();
        self.example_entries =
            examples::filter_examples(&self.example_query, self.example_category)
                .into_iter()
                .filter_map(|entry| all.iter().position(|candidate| candidate.id == entry.id))
                .collect();
        self.example_cache_key = Some(key);
    }

    fn refresh_formula_cache(&mut self) {
        let key = FormulaCacheKey {
            query: self.formula_query.clone(),
            subject: self.subject_filter.clone(),
            topic: self.topic_filter.clone(),
            level: self.level_filter.clone(),
            favorites_only: self.favorites_only,
            revision: self.store_revision,
        };
        if self.formula_cache_key.as_ref() == Some(&key) {
            return;
        }
        let filter = FormulaFilter {
            subject: self.subject_filter.clone(),
            topic: self.topic_filter.clone(),
            level: self.level_filter.clone(),
            favorites_only: self.favorites_only,
        };
        let refs = self.all_formula_refs();
        self.formula_entries =
            search_formulas(refs, &self.formula_query, &filter, &self.store.favorites)
                .into_iter()
                .map(|formula| formula.id.clone())
                .collect();
        self.formula_cache_key = Some(key);
    }

    pub fn select_formula(&mut self, id: &str) -> bool {
        if self.lookup_formula(id).is_none() {
            return false;
        }
        self.selected_formula_id = Some(id.to_string());
        self.status_message = None;
        if let Err(error) = self.store.record_recent_persist(&self.config_dir, id) {
            self.status_message = Some(error);
        }
        self.store_revision = self.store_revision.wrapping_add(1);
        true
    }

    pub fn toggle_favorite(&mut self, id: &str) -> bool {
        match self.store.toggle_favorite_persist(&self.config_dir, id) {
            Ok(favorite) => {
                self.status_message = Some(if favorite {
                    "Added to favorites.".to_string()
                } else {
                    "Removed from favorites.".to_string()
                });
                self.store_revision = self.store_revision.wrapping_add(1);
                favorite
            }
            Err(error) => {
                self.status_message = Some(error);
                false
            }
        }
    }

    pub fn begin_add_formula(&mut self) {
        let subject = self
            .subject_filter
            .clone()
            .filter(|subject| formulas::subjects().contains(&subject.as_str()))
            .unwrap_or_else(|| formulas::subjects()[0].to_string());
        let topic = self
            .topic_filter
            .clone()
            .filter(|topic| formulas::topics_for_subject(&subject).contains(&topic.as_str()))
            .or_else(|| {
                formulas::topics_for_subject(&subject)
                    .first()
                    .map(|s| s.to_string())
            })
            .unwrap_or_default();
        self.editor = Some(FormulaEditor::new(subject, topic));
        self.status_message = None;
    }

    pub fn begin_edit_formula(&mut self, id: &str) {
        if !self.store.is_custom(id) {
            self.status_message =
                Some("Built-in formulas are read-only and cannot be edited.".to_string());
            return;
        }
        if let Some(formula) = self.lookup_formula(id).cloned() {
            self.editor = Some(FormulaEditor::from_formula(&formula));
            self.status_message = None;
        }
    }

    pub fn cancel_editor(&mut self) {
        self.editor = None;
    }

    pub fn save_editor(&mut self) -> bool {
        let Some(editor) = self.editor.as_mut() else {
            return false;
        };
        let formula = editor.to_formula();
        let errors = validate_formula(&formula);
        if !errors.is_empty() {
            editor.errors = errors;
            return false;
        }
        let is_edit = editor.editing_id.is_some();
        let editor = self.editor.take().expect("editor checked above");
        let result = if is_edit {
            self.store.update_custom(&self.config_dir, formula)
        } else {
            self.store.create_custom(&self.config_dir, formula)
        };
        match result {
            Ok(saved) => {
                self.selected_formula_id = Some(saved.id.clone());
                self.status_message = Some(if is_edit {
                    format!("Updated formula \"{}\".", saved.title)
                } else {
                    format!("Added formula \"{}\".", saved.title)
                });
                self.store_revision = self.store_revision.wrapping_add(1);
                self.tab = BrowserTab::Formulas;
                true
            }
            Err(error) => {
                let mut editor = editor;
                editor.errors = vec![ValidationError {
                    field: "save",
                    message: format!("Could not save formula: {error}"),
                }];
                self.editor = Some(editor);
                false
            }
        }
    }

    pub fn delete_formula(&mut self, id: &str) -> bool {
        let title = self
            .lookup_formula(id)
            .map(|formula| formula.title.clone())
            .unwrap_or_default();
        match self.store.delete_custom(&self.config_dir, id) {
            Ok(()) => {
                if self.selected_formula_id.as_deref() == Some(id) {
                    self.selected_formula_id = None;
                }
                self.status_message = Some(format!("Deleted formula \"{title}\"."));
                self.store_revision = self.store_revision.wrapping_add(1);
                true
            }
            Err(error) => {
                self.status_message = Some(error);
                false
            }
        }
    }
}

fn show_formula_preview(
    ui: &mut egui::Ui,
    renderer: &mut MathRenderer,
    latex: &str,
    style: &MathStyle,
) {
    let latex = latex.trim();
    if latex.is_empty() {
        ui.weak("No LaTeX formula yet.");
        return;
    }
    match renderer.request(latex, style) {
        MathTextureState::Ready(texture) => {
            let max_width = ui.available_width().max(1.0);
            let desired = display_size(
                texture.resolution_vec2(),
                style.scale_percent,
                max_width,
                220.0,
            );
            ui.add(egui::Image::from_texture(&texture).fit_to_exact_size(desired));
        }
        MathTextureState::Pending => {
            ui.weak("Typesetting…");
        }
        MathTextureState::Failed => {
            ui.colored_label(
                ui.visuals().error_fg_color,
                "Could not typeset this LaTeX; showing source:",
            );
            ui.add(egui::Label::new(egui::RichText::new(latex).monospace()).wrap());
        }
    }
}

fn example_row(ui: &mut egui::Ui, entry: &ExampleEntry, height: f32) -> bool {
    let width = ui.available_width().max(1.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        if response.hovered() {
            ui.painter()
                .rect_filled(rect, 6.0, ui.visuals().widgets.hovered.bg_fill);
        }
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(egui::vec2(10.0, 6.0)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        child.style_mut().interaction.selectable_labels = false;
        child.set_width((width - 20.0).max(1.0));
        child.horizontal(|ui| {
            ui.add(egui::Label::new(egui::RichText::new(entry.title).strong()).selectable(false));
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!(
                        "{} · {}",
                        entry.category.label(),
                        entry.tags.join(", ")
                    ))
                    .weak(),
                )
                .selectable(false),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(egui::RichText::new("Load →").weak()).selectable(false));
            });
        });
        child.add(
            egui::Label::new(egui::RichText::new(entry.description).small())
                .wrap()
                .selectable(false),
        );
        child.add(
            egui::Label::new(egui::RichText::new(entry.input).monospace())
                .truncate()
                .selectable(false),
        );
    }
    response
        .on_hover_text(format!(
            "{}\nClick to load into input (replaces current text; does not run)",
            entry.description
        ))
        .clicked()
}

fn formula_row(
    ui: &mut egui::Ui,
    formula: &Formula,
    selected: bool,
    favorite: bool,
    custom: bool,
    height: f32,
) -> bool {
    let width = ui.available_width().max(1.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        if selected {
            ui.painter()
                .rect_filled(rect, 4.0, ui.visuals().selection.bg_fill);
        } else if response.hovered() {
            ui.painter()
                .rect_filled(rect, 4.0, ui.visuals().widgets.hovered.bg_fill);
        }
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(egui::vec2(8.0, 4.0)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        child.style_mut().interaction.selectable_labels = false;
        child.set_width((width - 16.0).max(1.0));
        child.horizontal(|ui| {
            if favorite {
                ui.add(egui::Label::new("★").selectable(false));
            }
            ui.add(
                egui::Label::new(egui::RichText::new(&formula.title).strong())
                    .truncate()
                    .selectable(false),
            );
            if custom {
                ui.add(egui::Label::new(egui::RichText::new("custom").weak()).selectable(false));
            }
        });
        child.add(
            egui::Label::new(
                egui::RichText::new(format!("{} · {}", formula.subject, formula.topic)).small(),
            )
            .truncate()
            .selectable(false),
        );
    }
    response
        .on_hover_text(format!("{}\n{}", formula.title, formula.description))
        .clicked()
}

fn example_tab_ui(ui: &mut egui::Ui, state: &mut BrowserState, action: &mut BrowserAction) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Search:");
        ui.add(
            egui::TextEdit::singleline(&mut state.example_query)
                .hint_text("Search title, description, tags, input...")
                .desired_width(300.0),
        );
        egui::ComboBox::from_id_salt("browser-example-category")
            .selected_text(
                state
                    .example_category
                    .map_or("All categories", |category| category.label()),
            )
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut state.example_category, None, "All categories");
                for category in ExampleCategory::ALL {
                    ui.selectable_value(
                        &mut state.example_category,
                        Some(*category),
                        category.label(),
                    );
                }
            });
        if ui.button("Clear").clicked() {
            state.example_query.clear();
            state.example_category = None;
        }
    });
    state.refresh_example_cache();
    let total = examples::all_examples().len();
    ui.weak(format!(
        "Showing {} of {} examples — click a row to load it into the input (replaces current text; does not run).",
        state.example_entries.len(),
        total
    ));
    ui.separator();

    let mut clicked: Option<String> = None;
    {
        let entries = &state.example_entries;
        egui::ScrollArea::vertical()
            .id_salt("browser-examples-scroll")
            .auto_shrink([false, false])
            .show_rows(ui, EXAMPLE_ROW_HEIGHT, entries.len(), |ui, range| {
                for index in range {
                    let entry = &examples::all_examples()[entries[index]];
                    if example_row(ui, entry, EXAMPLE_ROW_HEIGHT) {
                        clicked = Some(load_example_action(entry).load_input.unwrap_or_default());
                    }
                }
            });
    }
    if let Some(input) = clicked {
        action.load_input = Some(input);
        action.close = true;
    }
}

fn filter_sidebar_ui(ui: &mut egui::Ui, state: &mut BrowserState) {
    ui.strong("Subjects");
    if ui
        .selectable_label(state.subject_filter.is_none(), "All subjects")
        .clicked()
    {
        state.subject_filter = None;
        state.topic_filter = None;
    }
    for subject in formulas::subjects() {
        let selected = state.subject_filter.as_deref() == Some(subject);
        if ui
            .selectable_label(selected, egui::RichText::new(subject).small())
            .clicked()
        {
            state.subject_filter = if selected {
                None
            } else {
                Some(subject.to_string())
            };
            if let Some(topic) = &state.topic_filter {
                let valid = state.subject_filter.as_deref().is_none_or(|current| {
                    formulas::topics_for_subject(current).contains(&topic.as_str())
                });
                if !valid {
                    state.topic_filter = None;
                }
            }
        }
    }

    ui.add_space(6.0);
    ui.strong("Topics");
    if ui
        .selectable_label(state.topic_filter.is_none(), "All topics")
        .clicked()
    {
        state.topic_filter = None;
    }
    let topics: Vec<&'static str> = match state.subject_filter.as_deref() {
        Some(subject) => formulas::topics_for_subject(subject),
        None => formulas::all_topics(),
    };
    for topic in topics {
        let selected = state.topic_filter.as_deref() == Some(topic);
        if ui
            .selectable_label(selected, egui::RichText::new(topic).small())
            .clicked()
        {
            state.topic_filter = if selected {
                None
            } else {
                Some(topic.to_string())
            };
        }
    }

    ui.add_space(6.0);
    ui.strong("Level");
    if ui
        .selectable_label(state.level_filter.is_none(), "All levels")
        .clicked()
    {
        state.level_filter = None;
    }
    for level in LEVELS {
        let selected = state.level_filter.as_deref() == Some(*level);
        if ui
            .selectable_label(selected, egui::RichText::new(*level).small())
            .clicked()
        {
            state.level_filter = if selected {
                None
            } else {
                Some((*level).to_string())
            };
        }
    }

    ui.add_space(6.0);
    ui.checkbox(&mut state.favorites_only, "Favorites only");

    ui.add_space(8.0);
    ui.strong(format!("Favorites ({})", state.store.favorites.len()));
    let mut clicked: Option<String> = None;
    if state.store.favorites.is_empty() {
        ui.weak("No favorites yet");
    } else {
        let mut ids: Vec<String> = state.store.favorites.iter().cloned().collect();
        ids.sort();
        for id in ids {
            if let Some(formula) = state.lookup_formula(&id) {
                let selected = state.selected_formula_id.as_deref() == Some(id.as_str());
                if ui
                    .selectable_label(selected, format!("★ {}", formula.title))
                    .clicked()
                {
                    clicked = Some(id.clone());
                }
            }
        }
    }

    ui.add_space(6.0);
    ui.strong("Recent");
    if state.store.recent.is_empty() {
        ui.weak("No recent formulas");
    } else {
        let recent = state.store.recent.clone();
        for id in recent {
            if let Some(formula) = state.lookup_formula(&id) {
                let selected = state.selected_formula_id.as_deref() == Some(id.as_str());
                if ui
                    .selectable_label(selected, egui::RichText::new(&formula.title).small())
                    .clicked()
                {
                    clicked = Some(id.clone());
                }
            }
        }
    }
    if let Some(id) = clicked {
        state.select_formula(&id);
    }
}

fn status_error(status: &str) -> bool {
    let lower = status.to_ascii_lowercase();
    lower.contains("could not") || lower.contains("read-only") || lower.contains("failed")
}

fn formula_detail_ui(
    ui: &mut egui::Ui,
    state: &mut BrowserState,
    renderer: &mut MathRenderer,
    math_style: &MathStyle,
    action: &mut BrowserAction,
) {
    if let Some(status) = state.status_message.clone() {
        let color = if status_error(&status) {
            ui.visuals().error_fg_color
        } else {
            ui.visuals().weak_text_color()
        };
        ui.add(egui::Label::new(egui::RichText::new(status).small().color(color)).wrap());
        ui.add_space(4.0);
    }

    let Some(id) = state.selected_formula_id.clone() else {
        ui.weak("Select a formula from the list, or use Add formula to create your own.");
        return;
    };
    let Some(formula) = state.lookup_formula(&id).cloned() else {
        ui.weak("The selected formula is no longer available.");
        return;
    };
    let is_custom = state.is_custom(&id);

    ui.heading(&formula.title);
    ui.horizontal_wrapped(|ui| {
        ui.strong(&formula.subject);
        ui.weak("·");
        ui.label(&formula.topic);
        ui.weak("·");
        ui.label(&formula.level);
        if is_custom {
            ui.label(egui::RichText::new("custom").small().strong());
        }
    });
    if !formula.tags.is_empty() {
        let tags = formula
            .tags
            .iter()
            .map(|tag| format!("#{tag}"))
            .collect::<Vec<_>>()
            .join(" ");
        ui.weak(tags);
    }
    ui.add_space(6.0);

    egui::Frame::group(ui.style())
        .fill(ui.visuals().faint_bg_color)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let preview_style = MathStyle {
                font_size: 34,
                ..math_style.clone()
            };
            show_formula_preview(ui, renderer, &formula.latex, &preview_style);
        });

    if !formula.description.trim().is_empty() {
        ui.add_space(4.0);
        ui.add(egui::Label::new(&formula.description).wrap());
    }

    ui.add_space(6.0);
    let mut typst_request = false;
    let mut typst_error: Option<String> = None;
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Copy LaTeX")
            .on_hover_text("Copy the formula LaTeX source")
            .clicked()
        {
            ui.ctx().copy_text(formula.latex.clone());
            state.status_message = Some("Copied LaTeX.".to_string());
        }

        let sage = formula
            .sage_equivalent
            .as_deref()
            .map(str::trim)
            .filter(|sage| !sage.is_empty());
        let sage_resp = ui.add_enabled(sage.is_some(), egui::Button::new("Copy Sage"));
        let sage_resp = if sage.is_some() {
            sage_resp.on_hover_text("Copy the Sage equivalent")
        } else {
            sage_resp.on_disabled_hover_text("No Sage equivalent for this formula")
        };
        if sage_resp.clicked() {
            if let Some(sage) = sage {
                ui.ctx().copy_text(sage.to_string());
                state.status_message = Some("Copied Sage.".to_string());
            }
        }

        match state.typst.status(FORMULA_TYPST_ID, &formula.latex) {
            Some(TypstStatus::Pending) => {
                ui.add_enabled(false, egui::Button::new("Converting…"))
                    .on_disabled_hover_text("Converting LaTeX to Typst with pandoc…");
            }
            Some(TypstStatus::Ready(converted)) => {
                if ui
                    .button("Copy Typst")
                    .on_hover_text("Copy Typst math body (wrap in $…$ in Typst)")
                    .clicked()
                {
                    ui.ctx().copy_text(converted.clone());
                    state.status_message = Some("Copied Typst.".to_string());
                }
            }
            Some(TypstStatus::Failed(message)) => {
                typst_error = Some(message.clone());
                if ui
                    .button("Copy Typst")
                    .on_hover_text("Retry conversion with pandoc")
                    .clicked()
                {
                    typst_request = true;
                }
            }
            None => {
                if ui
                    .button("Copy Typst")
                    .on_hover_text("Convert and copy Typst math body via pandoc")
                    .clicked()
                {
                    typst_request = true;
                }
            }
        }

        let insert = formula_insert_input(&formula);
        let insert_resp = ui.add_enabled(insert.is_some(), egui::Button::new("Insert into input"));
        let insert_resp = if insert.is_some() {
            insert_resp.on_hover_text(
                "Load the friendly example (or sage: equivalent) into the input; does not run",
            )
        } else {
            insert_resp.on_disabled_hover_text("No friendly example or Sage equivalent to insert")
        };
        if insert_resp.clicked() {
            let insert_action = insert_formula_action(&formula);
            if insert_action.load_input.is_some() {
                action.load_input = insert_action.load_input;
                action.close = true;
            }
        }

        let favorite = state.store.favorites.contains(&id);
        if ui
            .button(if favorite {
                "★ Unfavorite"
            } else {
                "☆ Favorite"
            })
            .clicked()
        {
            state.toggle_favorite(&id);
        }

        if is_custom {
            if ui.button("Edit").clicked() {
                state.begin_edit_formula(&id);
            }
            if ui.button("Delete").clicked() {
                state.delete_formula(&id);
            }
        }
    });
    if typst_request {
        state
            .typst
            .request(ui.ctx(), FORMULA_TYPST_ID, &formula.latex);
        state.status_message = Some(TYPST_CONVERTING_STATUS.to_string());
    }
    if let Some(message) = typst_error {
        ui.colored_label(
            ui.visuals().error_fg_color,
            format!("Copy Typst failed: {message}"),
        );
    }

    ui.add_space(8.0);
    if !formula.variables.is_empty() {
        ui.strong("Variables");
        for variable in &formula.variables {
            ui.horizontal_wrapped(|ui| {
                ui.monospace(egui::RichText::new(&variable.symbol).strong());
                ui.label("—");
                ui.add(egui::Label::new(&variable.meaning).wrap());
                if !variable.units.trim().is_empty() {
                    ui.weak(format!("[{}]", variable.units));
                }
            });
        }
        ui.add_space(4.0);
    }
    if !formula.assumptions.is_empty() {
        ui.strong("Assumptions & conditions");
        for item in &formula.assumptions {
            ui.add(egui::Label::new(format!("• {item}")).wrap());
        }
        ui.add_space(4.0);
    }
    if !formula.notes.is_empty() {
        ui.strong("Notes");
        for item in &formula.notes {
            ui.add(egui::Label::new(format!("• {item}")).wrap());
        }
        ui.add_space(4.0);
    }
    if !formula.alternate_forms.is_empty() {
        ui.strong("Alternate forms");
        for item in &formula.alternate_forms {
            ui.add(egui::Label::new(egui::RichText::new(item).monospace()).wrap());
        }
        ui.add_space(4.0);
    }
    if !formula.constants.is_empty() {
        ui.strong("Constants");
        for item in &formula.constants {
            ui.add(egui::Label::new(egui::RichText::new(item).monospace()).wrap());
        }
        ui.add_space(4.0);
    }
    if let Some(example) = formula.friendly_example.as_deref() {
        ui.strong("Friendly example");
        ui.add(egui::Label::new(egui::RichText::new(example).monospace()).wrap());
        ui.add_space(4.0);
    }
    if let Some(sage) = formula.sage_equivalent.as_deref() {
        ui.strong("Sage equivalent");
        ui.add(egui::Label::new(egui::RichText::new(sage).monospace()).wrap());
    }
}

fn formula_tab_ui(
    ui: &mut egui::Ui,
    state: &mut BrowserState,
    renderer: &mut MathRenderer,
    math_style: &MathStyle,
    action: &mut BrowserAction,
) {
    let body_height = ui.available_height().max(240.0);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(170.0, body_height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("browser-formula-filters")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        filter_sidebar_ui(ui, state);
                    });
            },
        );
        ui.separator();
        ui.allocate_ui_with_layout(
            egui::vec2(300.0, body_height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.formula_query)
                        .hint_text("Search formulas...")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(2.0);
                state.refresh_formula_cache();
                ui.weak(format!("{} formulas", state.formula_entries.len()));
                ui.separator();
                let mut clicked: Option<String> = None;
                {
                    let state_ref: &BrowserState = state;
                    let entries = &state_ref.formula_entries;
                    let selected = state_ref.selected_formula_id.as_deref();
                    egui::ScrollArea::vertical()
                        .id_salt("browser-formulas-scroll")
                        .auto_shrink([false, false])
                        .show_rows(ui, FORMULA_ROW_HEIGHT, entries.len(), |ui, range| {
                            for index in range {
                                let id = &entries[index];
                                let Some(formula) = state_ref.lookup_formula(id) else {
                                    continue;
                                };
                                let selected_row = selected == Some(id.as_str());
                                let favorite = state_ref.store.favorites.contains(id);
                                let custom = state_ref.store.is_custom(id);
                                if formula_row(
                                    ui,
                                    formula,
                                    selected_row,
                                    favorite,
                                    custom,
                                    FORMULA_ROW_HEIGHT,
                                ) {
                                    clicked = Some(id.clone());
                                }
                            }
                        });
                }
                if let Some(id) = clicked {
                    state.select_formula(&id);
                }
            },
        );
        ui.separator();
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width().max(180.0), body_height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("browser-formula-detail")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        formula_detail_ui(ui, state, renderer, math_style, action);
                    });
            },
        );
    });
}

struct EditorAction {
    save: bool,
    cancel: bool,
}

fn field_errors(ui: &mut egui::Ui, errors: &[ValidationError], field: &str) {
    for error in errors.iter().filter(|error| error.field == field) {
        ui.colored_label(ui.visuals().error_fg_color, &error.message);
    }
}

fn editor_ui(
    ui: &mut egui::Ui,
    editor: &mut FormulaEditor,
    renderer: &mut MathRenderer,
    math_style: &MathStyle,
) -> EditorAction {
    editor.refresh_latex_check();
    let mut action = EditorAction {
        save: false,
        cancel: false,
    };
    let mut changed = false;

    ui.heading(if editor.editing_id.is_some() {
        "Edit formula"
    } else {
        "Add formula"
    });
    ui.weak(
        "Required: title, subject, topic, LaTeX formula, description. Custom formulas persist to config_dir/formulas.json; built-ins stay read-only.",
    );
    ui.separator();

    egui::ScrollArea::vertical()
        .id_salt("browser-editor-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for error in editor.errors.iter().filter(|error| error.field == "save") {
                ui.colored_label(ui.visuals().error_fg_color, &error.message);
            }

            ui.label("Title *");
            if ui
                .add(egui::TextEdit::singleline(&mut editor.title).desired_width(f32::INFINITY))
                .changed()
            {
                changed = true;
            }
            field_errors(ui, &editor.errors, "title");

            ui.add_space(4.0);
            ui.label("Subject *");
            ui.horizontal(|ui| {
                if ui
                    .add(egui::TextEdit::singleline(&mut editor.subject).desired_width(240.0))
                    .changed()
                {
                    changed = true;
                }
                egui::ComboBox::from_id_salt("browser-editor-subject-pick")
                    .selected_text("Pick existing")
                    .show_ui(ui, |ui| {
                        for subject in formulas::subjects() {
                            if ui.selectable_label(false, subject).clicked() {
                                editor.subject = subject.to_string();
                                changed = true;
                            }
                        }
                    });
            });
            field_errors(ui, &editor.errors, "subject");

            ui.add_space(4.0);
            ui.label("Topic *");
            ui.horizontal(|ui| {
                if ui
                    .add(egui::TextEdit::singleline(&mut editor.topic).desired_width(240.0))
                    .changed()
                {
                    changed = true;
                }
                egui::ComboBox::from_id_salt("browser-editor-topic-pick")
                    .selected_text("Pick existing")
                    .show_ui(ui, |ui| {
                        let topics = if formulas::subjects().contains(&editor.subject.trim()) {
                            formulas::topics_for_subject(editor.subject.trim())
                        } else {
                            formulas::all_topics()
                        };
                        for topic in topics {
                            if ui.selectable_label(false, topic).clicked() {
                                editor.topic = topic.to_string();
                                changed = true;
                            }
                        }
                    });
            });
            field_errors(ui, &editor.errors, "topic");

            ui.add_space(4.0);
            ui.label("Tags (comma-separated)");
            if ui
                .add(
                    egui::TextEdit::singleline(&mut editor.tags)
                        .hint_text("e.g. mechanics, energy")
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                changed = true;
            }

            ui.add_space(4.0);
            ui.label("Level");
            egui::ComboBox::from_id_salt("browser-editor-level")
                .selected_text(editor.level.as_str())
                .show_ui(ui, |ui| {
                    for level in LEVELS {
                        if ui
                            .selectable_value(&mut editor.level, (*level).to_string(), *level)
                            .clicked()
                        {
                            changed = true;
                        }
                    }
                });

            ui.add_space(8.0);
            ui.label("LaTeX formula *");
            if ui
                .add(
                    egui::TextEdit::multiline(&mut editor.latex)
                        .hint_text(r"e.g. E = \frac{1}{2} m v^2")
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace),
                )
                .changed()
            {
                changed = true;
            }
            if let Some((_, Err(error))) = editor
                .latex_check
                .as_ref()
                .filter(|(_, result)| result.is_err())
            {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
            egui::Frame::group(ui.style())
                .fill(ui.visuals().faint_bg_color)
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let ready = matches!(editor.latex_check.as_ref(), Some((_, Ok(()))));
                    if ready {
                        let preview_style = MathStyle {
                            font_size: 24,
                            ..math_style.clone()
                        };
                        show_formula_preview(ui, renderer, &editor.latex, &preview_style);
                    } else {
                        ui.weak("Live preview appears when the LaTeX is valid.");
                    }
                });

            ui.add_space(6.0);
            ui.label("Description *");
            if ui
                .add(
                    egui::TextEdit::multiline(&mut editor.description)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                changed = true;
            }
            field_errors(ui, &editor.errors, "description");

            ui.add_space(8.0);
            ui.strong("Variable legend");
            let mut remove_index = None;
            for (index, variable) in editor.variables.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut variable.symbol)
                                .hint_text("symbol")
                                .desired_width(80.0),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut variable.meaning)
                                .hint_text("meaning")
                                .desired_width(230.0),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut variable.units)
                                .hint_text("units")
                                .desired_width(100.0),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui.small_button("Remove").clicked() {
                        remove_index = Some(index);
                    }
                });
            }
            if let Some(index) = remove_index {
                editor.variables.remove(index);
                changed = true;
            }
            if ui.button("Add variable").clicked() {
                editor.variables.push(FormulaVariable::default());
                changed = true;
            }
            field_errors(ui, &editor.errors, "variables");

            ui.add_space(8.0);
            ui.label("Assumptions & conditions (one per line)");
            if ui
                .add(
                    egui::TextEdit::multiline(&mut editor.assumptions)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                changed = true;
            }
            ui.label("Notes (one per line)");
            if ui
                .add(
                    egui::TextEdit::multiline(&mut editor.notes)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                changed = true;
            }
            ui.label("Alternate forms (one per line)");
            if ui
                .add(
                    egui::TextEdit::multiline(&mut editor.alternate_forms)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace),
                )
                .changed()
            {
                changed = true;
            }
            ui.label("Constants (one per line)");
            if ui
                .add(
                    egui::TextEdit::multiline(&mut editor.constants)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace),
                )
                .changed()
            {
                changed = true;
            }
            ui.label("Friendly example (optional, compiles as friendly input)");
            if ui
                .add(
                    egui::TextEdit::singleline(&mut editor.friendly_example)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace),
                )
                .changed()
            {
                changed = true;
            }
            ui.label("Sage equivalent (optional)");
            if ui
                .add(
                    egui::TextEdit::singleline(&mut editor.sage_equivalent)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace),
                )
                .changed()
            {
                changed = true;
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    action.save = true;
                }
                if ui.button("Cancel").clicked() {
                    action.cancel = true;
                }
            });
        });

    if changed {
        editor.errors.clear();
    }
    action
}

fn reconcile_typst_outcome(status_message: &mut Option<String>, outcome: &TypstOutcome) {
    let id = match outcome {
        TypstOutcome::Copied { id, .. } | TypstOutcome::Failed { id, .. } => *id,
    };
    if id != FORMULA_TYPST_ID || status_message.as_deref() != Some(TYPST_CONVERTING_STATUS) {
        return;
    }
    match outcome {
        TypstOutcome::Copied { .. } => {
            *status_message = Some("Copied Typst.".to_string());
        }
        TypstOutcome::Failed { .. } => {
            // The failure is displayed inline from the cached Typst status.
            *status_message = None;
        }
    }
}

/// Render the non-modal, resizable Examples & Formulas browser window.
///
/// Pure state changes and actions are collected in [`BrowserAction`]; the
/// caller applies input loading to the main editor after the frame.
pub fn browser_window_ui(
    ctx: &egui::Context,
    state: &mut BrowserState,
    renderer: &mut MathRenderer,
    math_style: &MathStyle,
) -> BrowserAction {
    let mut action = BrowserAction::default();
    if !state.open {
        return action;
    }
    for outcome in state.typst.poll(ctx) {
        reconcile_typst_outcome(&mut state.status_message, &outcome);
    }
    let mut open = true;
    egui::Window::new("Examples & Formulas")
        .id(egui::Id::unique("localcas-browser-window"))
        .open(&mut open)
        .resizable(true)
        .collapsible(false)
        .default_size([1080.0, 660.0])
        .min_size([720.0, 440.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut state.tab, BrowserTab::Examples, "Examples");
                ui.selectable_value(&mut state.tab, BrowserTab::Formulas, "Formulas");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if state.tab == BrowserTab::Formulas
                        && state.editor.is_none()
                        && ui
                            .button("Add formula")
                            .on_hover_text("Create a custom formula saved in formulas.json")
                            .clicked()
                    {
                        state.begin_add_formula();
                    }
                });
            });
            ui.separator();

            match state.tab {
                BrowserTab::Examples => example_tab_ui(ui, state, &mut action),
                BrowserTab::Formulas => {
                    if state.editor.is_some() {
                        let editor_action = {
                            let editor = state.editor.as_mut().expect("editor is present");
                            editor_ui(ui, editor, renderer, math_style)
                        };
                        if editor_action.cancel {
                            state.cancel_editor();
                        } else if editor_action.save {
                            state.save_editor();
                        }
                    } else {
                        formula_tab_ui(ui, state, renderer, math_style, &mut action);
                    }
                }
            }
        });
    if !open || action.close {
        state.open = false;
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(name: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!(
                "localcas-browser-test-{}-{}-{}",
                std::process::id(),
                name,
                nanos
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn path(&self) -> PathBuf {
            self.0.clone()
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn opening_tabs_and_toggle_state_preserve_filters() {
        let dir = TestDir::new("open");
        let mut state = BrowserState::new(dir.path());
        assert!(!state.open);
        state.open_examples();
        assert!(state.open);
        assert_eq!(state.tab, BrowserTab::Examples);
        state.example_query = "laplace".into();
        state.example_category = Some(ExampleCategory::Calculus);
        state.open_formulas();
        assert!(state.open);
        assert_eq!(state.tab, BrowserTab::Formulas);
        state.subject_filter = Some("Mechanics".into());
        state.open_examples();
        assert_eq!(state.example_query, "laplace");
        assert_eq!(state.example_category, Some(ExampleCategory::Calculus));
        state.open_formulas();
        assert_eq!(state.subject_filter.as_deref(), Some("Mechanics"));
    }

    #[test]
    fn add_save_edit_favorite_delete_custom_formula_persists() {
        let dir = TestDir::new("crud");
        let config = dir.path();
        let mut state = BrowserState::new(config.clone());
        state.open_formulas();
        state.begin_add_formula();
        let editor = state.editor.as_mut().expect("editor opened");
        assert_eq!(editor.subject, "Mechanics");
        assert_eq!(editor.topic, "Kinematics");
        assert_eq!(editor.level, "Introductory");

        // Invalid required fields and invalid LaTeX are rejected with inline errors.
        editor.latex = r"\frac{".into();
        assert!(!state.save_editor());
        let editor = state.editor.as_ref().expect("editor stays open");
        let fields: Vec<&str> = editor.errors.iter().map(|error| error.field).collect();
        for field in ["title", "latex", "description"] {
            assert!(fields.contains(&field), "missing {field}: {fields:?}");
        }
        let editor = state.editor.as_mut().unwrap();
        editor.title = "Custom kinetic energy".into();
        editor.subject = "Mechanics".into();
        editor.topic = "Kinematics".into();
        editor.latex = r"K = \frac{1}{2} m v^{2}".into();
        editor.description = "Custom kinetic energy definition.".into();
        editor.tags = "energy, mechanics".into();
        editor.variables.push(FormulaVariable {
            symbol: "m".into(),
            meaning: "mass".into(),
            units: "kg".into(),
        });
        editor.variables.push(FormulaVariable::default());
        assert!(state.save_editor());
        assert!(state.editor.is_none());
        let saved_id = state
            .selected_formula_id
            .clone()
            .expect("saved formula selected");
        assert!(saved_id.starts_with("user-"));
        let saved = state
            .lookup_formula(&saved_id)
            .expect("custom saved")
            .clone();
        assert_eq!(saved.title, "Custom kinetic energy");
        assert_eq!(saved.tags, vec!["energy", "mechanics"]);
        assert_eq!(saved.variables.len(), 1, "blank variable rows are removed");
        assert_eq!(saved.id, saved_id);
        assert!(state.is_custom(&saved_id));

        // Persists across relaunch.
        let mut reloaded = BrowserState::new(config.clone());
        assert!(reloaded.lookup_formula(&saved_id).is_some());
        assert!(reloaded.is_custom(&saved_id));

        // Edit preserves id.
        reloaded.begin_edit_formula(&saved_id);
        let editor = reloaded.editor.as_mut().expect("edit editor");
        assert_eq!(editor.editing_id.as_deref(), Some(saved_id.as_str()));
        assert_eq!(editor.title, "Custom kinetic energy");
        editor.title = "Edited kinetic energy".into();
        assert!(reloaded.save_editor());
        let edited = reloaded.lookup_formula(&saved_id).unwrap().clone();
        assert_eq!(edited.id, saved_id);
        assert_eq!(edited.title, "Edited kinetic energy");
        assert_eq!(
            BrowserState::new(config.clone())
                .lookup_formula(&saved_id)
                .unwrap()
                .title,
            "Edited kinetic energy"
        );

        // Favorite and recent persist.
        assert!(reloaded.toggle_favorite(&saved_id));
        assert!(reloaded.store.favorites.contains(&saved_id));
        assert!(reloaded.select_formula(&saved_id));
        assert_eq!(
            reloaded.store.recent.first().map(String::as_str),
            Some(saved_id.as_str())
        );
        let reloaded = BrowserState::new(config.clone());
        assert!(reloaded.store.favorites.contains(&saved_id));
        assert_eq!(
            reloaded.store.recent.first().map(String::as_str),
            Some(saved_id.as_str())
        );

        // Delete removes only the custom formula and prunes stale favorite/recent ids.
        let mut reloaded = BrowserState::new(config);
        assert!(reloaded.delete_formula(&saved_id));
        assert!(reloaded.lookup_formula(&saved_id).is_none());
        assert!(reloaded.selected_formula_id.is_none());
        assert!(!reloaded.store.favorites.contains(&saved_id));
        assert!(!reloaded.store.recent.contains(&saved_id));
        let final_state = BrowserState::new(dir.path());
        assert!(final_state.lookup_formula(&saved_id).is_none());
        assert!(!final_state.store.favorites.contains(&saved_id));
        assert!(!final_state.store.recent.contains(&saved_id));
    }

    #[test]
    fn builtin_formulas_are_read_only_and_cannot_be_edited_or_deleted() {
        let dir = TestDir::new("readonly");
        let mut state = BrowserState::new(dir.path());
        let builtin = formulas::builtin_formulas()
            .first()
            .expect("builtin formula")
            .id
            .clone();
        state.begin_edit_formula(&builtin);
        assert!(state.editor.is_none());
        assert!(state
            .status_message
            .as_deref()
            .unwrap_or("")
            .contains("read-only"));
        assert!(!state.delete_formula(&builtin));
        assert!(state.lookup_formula(&builtin).is_some());
        assert!(!state.is_custom(&builtin));
    }

    #[test]
    fn filtered_formula_cache_honors_query_filters_level_and_favorites() {
        let dir = TestDir::new("filters");
        let mut state = BrowserState::new(dir.path());
        state.refresh_formula_cache();
        assert_eq!(
            state.formula_entries.len(),
            formulas::builtin_formulas().len()
        );

        state.formula_query = "QCD asymptotic freedom".into();
        state.refresh_formula_cache();
        assert!(!state.formula_entries.is_empty());
        assert!(state
            .formula_entries
            .iter()
            .any(|id| id == "hep-qcd-asymptotic-freedom"));

        state.formula_query.clear();
        state.subject_filter = Some(formulas::GRADUATE_SUBJECT.into());
        state.topic_filter = Some("QCD".into());
        state.level_filter = Some("Graduate".into());
        state.refresh_formula_cache();
        assert!(state.formula_entries.len() >= 10);
        assert!(state
            .formula_entries
            .iter()
            .all(|id| state.lookup_formula(id).unwrap().topic == "QCD"));

        let first = state.formula_entries[0].clone();
        state.favorites_only = true;
        state.refresh_formula_cache();
        assert!(state.formula_entries.is_empty(), "no favorites yet");
        state.toggle_favorite(&first);
        state.refresh_formula_cache();
        assert_eq!(state.formula_entries, vec![first]);
    }

    #[test]
    fn editor_draft_conversion_roundtrips_and_validates_live_latex() {
        let mut editor = FormulaEditor::new("Mechanics".into(), "Kinematics".into());
        let initial_fields: Vec<&str> = editor
            .validate()
            .into_iter()
            .map(|error| error.field)
            .collect();
        assert_eq!(initial_fields, vec!["title", "latex", "description"]);
        editor.title = "Velocity".into();
        editor.latex = "v = dx/dt".into();
        editor.description = "Velocity definition.".into();
        editor.tags = "velocity, motion, ".into();
        editor.assumptions = "Line one\n\nLine two\n".into();
        editor.notes = "Note".into();
        editor.friendly_example = "  2*3  ".into();
        editor.sage_equivalent = "  diff(x, t)  ".into();
        editor.variables.push(FormulaVariable {
            symbol: "v".into(),
            meaning: "velocity".into(),
            units: "m/s".into(),
        });
        assert!(editor.validate().is_empty());
        editor.refresh_latex_check();
        assert!(matches!(editor.latex_check, Some((_, Ok(())))));
        editor.latex = r"\frac{".into();
        editor.refresh_latex_check();
        assert!(matches!(editor.latex_check, Some((_, Err(_)))));
        let formula = editor.to_formula();
        assert_eq!(formula.tags, vec!["velocity", "motion"]);
        assert_eq!(formula.assumptions, vec!["Line one", "Line two"]);
        assert_eq!(formula.friendly_example.as_deref(), Some("2*3"));
        assert_eq!(formula.sage_equivalent.as_deref(), Some("diff(x, t)"));

        // Loading a built-in into the editor preserves fields and id for edit.
        let builtin = formulas::builtin_formulas()
            .iter()
            .find(|formula| formula.id == "mech-kinematics-v")
            .or_else(|| formulas::builtin_formulas().first())
            .unwrap();
        let roundtrip = FormulaEditor::from_formula(builtin).to_formula();
        assert_eq!(roundtrip.id, builtin.id);
        assert_eq!(roundtrip.title, builtin.title);
        assert_eq!(roundtrip.latex, builtin.latex);
        assert_eq!(roundtrip.variables, builtin.variables);
    }

    #[test]
    fn browser_window_renders_both_tabs_detail_and_editor_without_panicking() {
        let dir = TestDir::new("render");
        let ctx = egui::Context::default();
        let scheme = crate::app::scheme::scheme_by_id("dark_laboratory");
        let style = crate::app::scheme::math_style(&scheme, 1.0);
        let mut renderer = MathRenderer::new(&ctx);
        let mut state = BrowserState::new(dir.path());
        state.open_examples();
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        let output = ctx.run_ui(raw.clone(), |ui| {
            let action = browser_window_ui(ui.ctx(), &mut state, &mut renderer, &style);
            assert!(action.load_input.is_none());
            assert!(!action.close);
        });
        output.drop_without_applying_deltas();
        assert!(state.open);

        state.open_formulas();
        state.select_formula("mech-kinematics-v");
        let output = ctx.run_ui(raw.clone(), |ui| {
            let _ = browser_window_ui(ui.ctx(), &mut state, &mut renderer, &style);
        });
        output.drop_without_applying_deltas();
        assert_eq!(
            state.selected_formula_id.as_deref(),
            Some("mech-kinematics-v")
        );

        state.begin_add_formula();
        let output = ctx.run_ui(raw, |ui| {
            let _ = browser_window_ui(ui.ctx(), &mut state, &mut renderer, &style);
        });
        output.drop_without_applying_deltas();
        assert!(state.editor.is_some());
    }

    #[test]
    fn formula_insert_actions_are_pure_and_use_new_or_sage_input() {
        let friendly = Formula {
            friendly_example: Some("1/2*9.81*3^2".into()),
            sage_equivalent: Some("g*3**2/2".into()),
            ..Default::default()
        };
        assert_eq!(
            formula_insert_input(&friendly).as_deref(),
            Some("1/2*9.81*3^2")
        );
        assert_eq!(
            insert_formula_action(&friendly),
            BrowserAction {
                load_input: Some("1/2*9.81*3^2".to_string()),
                close: true,
            }
        );
        let sage_only = Formula {
            sage_equivalent: Some("factor(x**2 - 1)".into()),
            ..Default::default()
        };
        assert_eq!(
            formula_insert_input(&sage_only).as_deref(),
            Some("sage: factor(x**2 - 1)")
        );
        assert_eq!(
            insert_formula_action(&sage_only),
            BrowserAction {
                load_input: Some("sage: factor(x**2 - 1)".to_string()),
                close: true,
            }
        );
        let no_insert = Formula::default();
        assert_eq!(insert_formula_action(&no_insert), BrowserAction::default());

        let example = &examples::all_examples()[0];
        assert_eq!(
            load_example_action(example),
            BrowserAction {
                load_input: Some(example.input.to_string()),
                close: true,
            }
        );
    }

    #[test]
    fn typst_outcome_updates_converting_status_and_clears_on_failure() {
        let mut status = Some(TYPST_CONVERTING_STATUS.to_string());
        reconcile_typst_outcome(
            &mut status,
            &TypstOutcome::Copied {
                id: FORMULA_TYPST_ID,
                latex: "x".to_string(),
            },
        );
        assert_eq!(status.as_deref(), Some("Copied Typst."));

        let mut status = Some(TYPST_CONVERTING_STATUS.to_string());
        reconcile_typst_outcome(
            &mut status,
            &TypstOutcome::Failed {
                id: FORMULA_TYPST_ID,
                latex: "x".to_string(),
                message: "boom".to_string(),
            },
        );
        assert_eq!(status, None);

        // Other statuses and unrelated conversion ids are left untouched.
        let mut status = Some("Copied LaTeX.".to_string());
        reconcile_typst_outcome(
            &mut status,
            &TypstOutcome::Copied {
                id: FORMULA_TYPST_ID,
                latex: "x".to_string(),
            },
        );
        assert_eq!(status.as_deref(), Some("Copied LaTeX."));

        let mut status = Some(TYPST_CONVERTING_STATUS.to_string());
        reconcile_typst_outcome(
            &mut status,
            &TypstOutcome::Copied {
                id: FORMULA_TYPST_ID + 1,
                latex: "x".to_string(),
            },
        );
        assert_eq!(status.as_deref(), Some(TYPST_CONVERTING_STATUS));
    }

    fn collect_text_shapes(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(text) => {
                out.push((text.galley.text().to_string(), text.visual_bounding_rect()));
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect_text_shapes(shape, out);
                }
            }
            _ => {}
        }
    }

    fn rendered_texts(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
        let mut out = Vec::new();
        for clipped in &output.shapes {
            collect_text_shapes(&clipped.shape, &mut out);
        }
        out
    }

    fn row_test_input(events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            events,
            ..Default::default()
        }
    }

    fn label_selection_active(ctx: &egui::Context) -> bool {
        ctx.plugin::<egui::text_selection::LabelSelectionState>()
            .lock()
            .has_selection()
    }

    fn run_row_frame(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        mut render: impl FnMut(&mut egui::Ui) -> bool,
    ) -> (bool, Vec<(String, egui::Rect)>, bool) {
        let mut clicked = false;
        let output = ctx.run_ui(row_test_input(events), |ui| {
            ui.set_width(700.0);
            clicked |= render(ui);
        });
        let texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        let selecting = label_selection_active(ctx);
        (clicked, texts, selecting)
    }

    fn assert_row_text_click_works(
        ctx: &egui::Context,
        text: &str,
        mut render: impl FnMut(&mut egui::Ui) -> bool,
    ) {
        let (_, texts, _) = run_row_frame(ctx, vec![], &mut render);
        let rect = texts
            .iter()
            .find(|(rendered, _)| rendered == text)
            .unwrap_or_else(|| {
                panic!(
                    "row text {text:?} was not rendered; got {:?}",
                    texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                )
            })
            .1;
        let pos = rect.center();
        let mut clicked = false;
        let mut selecting = false;
        for events in [
            vec![egui::Event::PointerMoved(pos)],
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            vec![],
        ] {
            let (frame_clicked, _, frame_selecting) = run_row_frame(ctx, events, &mut render);
            clicked |= frame_clicked;
            selecting |= frame_selecting;
        }
        assert!(
            clicked,
            "clicking directly on row text {text:?} must report a row click"
        );
        assert!(
            !selecting,
            "clicking directly on row text {text:?} must not start label text selection"
        );
    }

    #[test]
    fn example_row_accepts_clicks_on_all_text_without_label_selection() {
        let entry = &examples::all_examples()[0];
        let targets = [
            entry.title.to_string(),
            format!("{} · {}", entry.category.label(), entry.tags.join(", ")),
            entry.description.to_string(),
            entry.input.to_string(),
            "Load →".to_string(),
        ];
        for target in targets {
            let ctx = egui::Context::default();
            assert_row_text_click_works(&ctx, &target, |ui| {
                example_row(ui, entry, EXAMPLE_ROW_HEIGHT)
            });
        }
    }

    #[test]
    fn formula_row_accepts_clicks_on_all_text_without_label_selection() {
        let formula = formulas::builtin_formulas()
            .iter()
            .find(|formula| formula.id == "mech-kinematics-v")
            .expect("builtin formula present");
        let targets = [
            "★".to_string(),
            formula.title.clone(),
            "custom".to_string(),
            format!("{} · {}", formula.subject, formula.topic),
        ];
        for target in targets {
            let ctx = egui::Context::default();
            assert_row_text_click_works(&ctx, &target, |ui| {
                formula_row(ui, formula, false, true, true, FORMULA_ROW_HEIGHT)
            });
        }
    }

    fn browser_test_input(events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            events,
            ..Default::default()
        }
    }

    fn click_events(pos: egui::Pos2) -> [Vec<egui::Event>; 4] {
        [
            vec![egui::Event::PointerMoved(pos)],
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            vec![],
        ]
    }

    #[test]
    fn browser_window_row_text_clicks_load_example_and_select_formula() {
        let scheme = crate::app::scheme::scheme_by_id("dark_laboratory");
        let style = crate::app::scheme::math_style(&scheme, 1.0);

        // Clicking the example row title loads the example and closes the browser.
        {
            let dir = TestDir::new("row-click-example");
            let ctx = egui::Context::default();
            let mut renderer = MathRenderer::new(&ctx);
            let mut state = BrowserState::new(dir.path());
            let entry = &examples::all_examples()[0];
            state.open_examples();
            state.example_query = "mixed arithmetic".to_string();
            let mut run = |state: &mut BrowserState, events| {
                let mut action = BrowserAction::default();
                let output = ctx.run_ui(browser_test_input(events), |ui| {
                    action = browser_window_ui(ui.ctx(), state, &mut renderer, &style);
                });
                let texts = rendered_texts(&output);
                output.drop_without_applying_deltas();
                (texts, action)
            };
            // The window's first frame is an invisible sizing pass.
            let _ = run(&mut state, vec![]);
            let (texts, _) = run(&mut state, vec![]);
            let pos = texts
                .iter()
                .find(|(text, _)| text == entry.title)
                .unwrap_or_else(|| {
                    panic!(
                        "example row title rendered; got {:?}",
                        texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                    )
                })
                .1
                .center();
            let mut load_input = None;
            let mut close = false;
            let mut selecting = false;
            for events in click_events(pos) {
                let (_, action) = run(&mut state, events);
                load_input = load_input.or(action.load_input);
                close |= action.close;
                selecting |= label_selection_active(&ctx);
            }
            assert_eq!(load_input.as_deref(), Some(entry.input));
            assert!(close, "clicking example row text must close the browser");
            assert!(!selecting, "example row text click must not select text");
        }

        // Clicking the formula row title selects that formula.
        {
            let dir = TestDir::new("row-click-formula");
            let ctx = egui::Context::default();
            let mut renderer = MathRenderer::new(&ctx);
            let mut state = BrowserState::new(dir.path());
            let formula = formulas::builtin_formulas()
                .iter()
                .find(|formula| formula.id == "mech-kinematics-v")
                .expect("builtin formula present");
            state.open_formulas();
            state.formula_query = "Velocity as time derivative".to_string();
            let mut run = |state: &mut BrowserState, events| {
                let output = ctx.run_ui(browser_test_input(events), |ui| {
                    let _ = browser_window_ui(ui.ctx(), state, &mut renderer, &style);
                });
                let texts = rendered_texts(&output);
                output.drop_without_applying_deltas();
                texts
            };
            // The window's first frame is an invisible sizing pass.
            let _ = run(&mut state, vec![]);
            let texts = run(&mut state, vec![]);
            let pos = texts
                .iter()
                .find(|(text, _)| text == &formula.title)
                .unwrap_or_else(|| {
                    panic!(
                        "formula row title rendered; got {:?}",
                        texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                    )
                })
                .1
                .center();
            for events in click_events(pos) {
                let _ = run(&mut state, events);
                assert!(
                    !label_selection_active(&ctx),
                    "formula row text click must not select text"
                );
            }
            assert_eq!(
                state.selected_formula_id.as_deref(),
                Some(formula.id.as_str())
            );
        }
    }

    #[test]
    fn formula_detail_prose_remains_selectable() {
        let dir = TestDir::new("detail-prose");
        let ctx = egui::Context::default();
        let scheme = crate::app::scheme::scheme_by_id("dark_laboratory");
        let style = crate::app::scheme::math_style(&scheme, 1.0);
        let mut renderer = MathRenderer::new(&ctx);
        let mut state = BrowserState::new(dir.path());
        state.open_formulas();
        state.select_formula("mech-kinematics-v");
        let description = state
            .lookup_formula("mech-kinematics-v")
            .expect("builtin formula present")
            .description
            .clone();
        let mut action = BrowserAction::default();
        let mut run = |events| {
            let output = ctx.run_ui(row_test_input(events), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("browser-formula-detail-test")
                    .show(ui, |ui| {
                        formula_detail_ui(ui, &mut state, &mut renderer, &style, &mut action);
                    });
            });
            let texts = rendered_texts(&output);
            output.drop_without_applying_deltas();
            texts
        };
        let texts = run(vec![]);
        let rect = texts
            .iter()
            .find(|(text, _)| text == &description)
            .expect("formula description is rendered in detail prose")
            .1;
        let pos = rect.center();
        run(vec![egui::Event::PointerMoved(pos)]);
        run(vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert!(
            label_selection_active(&ctx),
            "ordinary formula detail prose must remain selectable"
        );
    }
}
