use std::path::PathBuf;

use crate::app::typst::TypstManager;
use crate::cas::manifest::{BackendManifest, CatalogKind};
use crate::cas::registry::builtin_registry;
use crate::cas::{BackendCapabilities, BackendFeature, BackendId};
use crate::constants::{
    CatalogConstant, CatalogFilter, ConstantCategory, ConstantSource, ConstantsCatalog,
    UNAVAILABLE_SCIPY_MESSAGE,
};
use crate::formulas::{
    self, formula_insert_input, search_formulas, validate_formula, Formula, FormulaFilter,
    FormulaStore, FormulaVariable, FormulaWorkbenchSession, ValidationError,
};
use crate::help::examples::{self, ExampleCategory, ExampleEntry};
use crate::help::guide::{self, GuideDocument, GuideExample, GuideSearchHit, GuideSection};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BrowserTab {
    #[default]
    Examples,
    Formulas,
    Constants,
    Guide,
}

/// Selected section in the embedded offline Guide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideSectionSelection {
    pub document_id: &'static str,
    pub section_id: String,
}

/// One formula-workbench calculation request submitted through the normal
/// lowering/worker path without touching editor or history state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormulaCalculationRequest {
    pub formula_id: String,
    pub token: u64,
    pub input: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BrowserAction {
    pub load_input: Option<String>,
    pub close: bool,
    pub refresh_constants: bool,
    pub formula_calculation: Option<FormulaCalculationRequest>,
}

/// Action produced by clicking an example row: load its input and close.
pub fn load_example_action(entry: &ExampleEntry) -> BrowserAction {
    BrowserAction {
        load_input: Some(entry.input.to_string()),
        close: true,
        refresh_constants: false,
        formula_calculation: None,
    }
}

/// Action produced by clicking `Load` on a Guide example: load its input into
/// the editor and close the browser without submitting or auto-running.
pub fn load_guide_example_action(example: &GuideExample) -> BrowserAction {
    BrowserAction {
        load_input: Some(example.input.clone()),
        close: true,
        refresh_constants: false,
        formula_calculation: None,
    }
}

/// Action produced by Insert for a formula: load the friendly example or
/// `sage: <equivalent>` input and close; disabled (empty action) otherwise.
pub fn insert_formula_action(formula: &Formula) -> BrowserAction {
    match formula_insert_input(formula) {
        Some(input) => BrowserAction {
            load_input: Some(input),
            close: true,
            refresh_constants: false,
            formula_calculation: None,
        },
        None => BrowserAction::default(),
    }
}

/// Action produced by Insert for a constant: load its canonical expression
/// (`golden_ratio`, `#c`, etc.) into the input and close without running.
pub fn insert_constant_action(constant: &CatalogConstant) -> BrowserAction {
    let insert = constant.insert.trim();
    if insert.is_empty() {
        BrowserAction::default()
    } else {
        BrowserAction {
            load_input: Some(insert.to_string()),
            close: true,
            refresh_constants: false,
            formula_calculation: None,
        }
    }
}

/// Payloads copied from the Constants detail pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstantCopyPayloads {
    pub name: String,
    pub value: String,
    pub units: Option<String>,
    pub latex: String,
    pub sage: String,
    pub python: Option<String>,
}

pub fn constant_copy_payloads(constant: &CatalogConstant) -> ConstantCopyPayloads {
    ConstantCopyPayloads {
        name: constant.insert.clone(),
        value: constant.value.clone(),
        units: constant
            .units
            .clone()
            .filter(|units| !units.trim().is_empty()),
        latex: constant.latex.clone(),
        sage: constant.sage.clone(),
        python: constant
            .python
            .clone()
            .filter(|python| !python.trim().is_empty()),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstantsLoadState {
    Loading,
    Ready,
    Unavailable(String),
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ConstantsCacheKey {
    query: String,
    source: Option<ConstantSource>,
    category: Option<ConstantCategory>,
    unit: String,
    revision: u64,
}

fn static_sage_catalog() -> ConstantsCatalog {
    ConstantsCatalog {
        available: false,
        codata: None,
        entries: ConstantsCatalog::static_sage_entries(),
        error: None,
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
    pub expression: Option<String>,
    pub output_symbol: Option<String>,
    pub workbench_unavailable: Option<String>,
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
            expression: None,
            output_symbol: None,
            workbench_unavailable: None,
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
            expression: formula.expression.clone(),
            output_symbol: formula.output_symbol.clone(),
            workbench_unavailable: formula.workbench_unavailable.clone(),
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
            expression: self.expression.clone(),
            output_symbol: self.output_symbol.clone(),
            workbench_unavailable: self.workbench_unavailable.clone(),
        }
    }

    pub fn validate(&self) -> Vec<ValidationError> {
        validate_formula(&self.to_formula())
    }

    /// Revalidate one edited field while preserving all other field errors and
    /// any save I/O error.
    pub fn revalidate_field(&mut self, field: &'static str) {
        self.errors.retain(|error| error.field != field);
        let fresh: Vec<ValidationError> = self
            .validate()
            .into_iter()
            .filter(|error| error.field == field)
            .collect();
        self.errors.extend(fresh);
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
    pub(crate) formula_workbench: Option<FormulaWorkbenchSession>,
    formula_token_floor: u64,
    pub pending_delete_formula_id: Option<String>,
    pub store: FormulaStore,
    pub config_dir: PathBuf,
    pub typst: TypstManager,
    pub status_message: Option<String>,
    pub constants_query: String,
    pub constants_source: Option<ConstantSource>,
    pub constants_category: Option<ConstantCategory>,
    pub constants_unit: String,
    pub selected_constant_id: Option<String>,
    pub constants_catalog: ConstantsCatalog,
    pub constants_status: ConstantsLoadState,
    pub constants_message: Option<String>,
    active_backend: BackendId,
    active_display_name: String,
    active_capabilities: BackendCapabilities,
    active_catalog_kind: CatalogKind,
    inline_catalog: Option<ConstantsCatalog>,
    pub guide_query: String,
    pub guide_topic: Option<String>,
    pub selected_guide_section: Option<GuideSectionSelection>,
    pub(super) example_entries: Vec<usize>,
    example_cache_key: Option<(String, Option<ExampleCategory>)>,
    pub(super) formula_entries: Vec<String>,
    formula_cache_key: Option<FormulaCacheKey>,
    store_revision: u64,
    pub(super) constants_entries: Vec<String>,
    constants_cache_key: Option<ConstantsCacheKey>,
    constants_revision: u64,
    pub(super) guide_hits: Vec<GuideSearchHit>,
    guide_cache_key: Option<(String, Option<String>)>,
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
            formula_workbench: None,
            formula_token_floor: 0,
            pending_delete_formula_id: None,
            store,
            config_dir,
            typst: TypstManager::new(),
            status_message: None,
            constants_query: String::new(),
            constants_source: None,
            constants_category: None,
            constants_unit: String::new(),
            selected_constant_id: None,
            constants_catalog: static_sage_catalog(),
            constants_status: ConstantsLoadState::Loading,
            constants_message: None,
            active_backend: BackendId::Sage,
            active_display_name: BackendId::Sage.display_name().to_string(),
            active_capabilities: BackendCapabilities::sage(),
            active_catalog_kind: CatalogKind::Worker,
            inline_catalog: None,
            guide_query: String::new(),
            guide_topic: None,
            selected_guide_section: None,
            example_entries: Vec::new(),
            example_cache_key: None,
            formula_entries: Vec::new(),
            formula_cache_key: None,
            store_revision: 0,
            constants_entries: Vec::new(),
            constants_cache_key: None,
            constants_revision: 0,
            guide_hits: Vec::new(),
            guide_cache_key: None,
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

    pub fn open_constants(&mut self) {
        self.open = true;
        self.tab = BrowserTab::Constants;
    }

    /// Open the shared browser on the embedded offline Guide tab.
    pub fn open_guide(&mut self) {
        self.open = true;
        self.tab = BrowserTab::Guide;
        self.refresh_guide_cache();
    }

    pub(super) fn refresh_guide_cache(&mut self) {
        let key = (self.guide_query.clone(), self.guide_topic.clone());
        if self.guide_cache_key.as_ref() != Some(&key) {
            self.guide_hits =
                guide::search_sections(&self.guide_query, self.guide_topic.as_deref());
            self.guide_cache_key = Some(key);
        }
        self.sync_guide_selection();
    }

    fn sync_guide_selection(&mut self) {
        let visible = self
            .selected_guide_section
            .as_ref()
            .is_some_and(|selection| {
                self.guide_hits.iter().any(|hit| {
                    hit.document_id == selection.document_id
                        && hit.section_id == selection.section_id
                })
            });
        if !visible {
            self.selected_guide_section =
                self.guide_hits.first().map(|hit| GuideSectionSelection {
                    document_id: hit.document_id,
                    section_id: hit.section_id.clone(),
                });
        }
    }

    /// Select a Guide section by topic id and section id. Missing topics or
    /// sections leave the current selection unchanged and return `false`.
    pub fn select_guide_section(&mut self, document_id: &str, section_id: &str) -> bool {
        let Some(doc) = guide::document(document_id) else {
            return false;
        };
        if doc.section(section_id).is_none() {
            return false;
        }
        self.selected_guide_section = Some(GuideSectionSelection {
            document_id: doc.id,
            section_id: section_id.to_string(),
        });
        true
    }

    /// Currently selected embedded Guide document and section.
    pub fn selected_guide(&self) -> Option<(&'static GuideDocument, &'static GuideSection)> {
        let selection = self.selected_guide_section.as_ref()?;
        let doc = guide::document(selection.document_id)?;
        let section = doc.section(&selection.section_id)?;
        Some((doc, section))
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

    pub(super) fn refresh_example_cache(&mut self) {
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

    pub(super) fn refresh_formula_cache(&mut self) {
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

    pub(super) fn refresh_constants_cache(&mut self) {
        let key = ConstantsCacheKey {
            query: self.constants_query.clone(),
            source: self.constants_source.clone(),
            category: self.constants_category,
            unit: self.constants_unit.clone(),
            revision: self.constants_revision,
        };
        if self.constants_cache_key.as_ref() == Some(&key) {
            return;
        }
        let filter = CatalogFilter {
            source: self.constants_source.clone(),
            category: self.constants_category,
            unit: self.constants_unit.clone(),
            query: self.constants_query.clone(),
        };
        self.constants_entries = self
            .constants_catalog
            .filter(&filter)
            .into_iter()
            .map(|constant| constant.id.clone())
            .collect();
        self.constants_cache_key = Some(key);
    }

    pub fn lookup_constant(&self, id: &str) -> Option<&CatalogConstant> {
        self.constants_catalog.get(id)
    }

    pub fn selected_constant(&self) -> Option<&CatalogConstant> {
        self.selected_constant_id
            .as_deref()
            .and_then(|id| self.lookup_constant(id))
    }

    pub fn select_constant(&mut self, id: &str) -> bool {
        if self.lookup_constant(id).is_none() {
            return false;
        }
        self.selected_constant_id = Some(id.to_string());
        self.constants_message = None;
        true
    }

    fn invalidate_constants_cache(&mut self) {
        self.constants_revision = self.constants_revision.wrapping_add(1);
        self.constants_cache_key = None;
        if let Some(id) = &self.selected_constant_id {
            if self.constants_catalog.get(id).is_none() {
                self.selected_constant_id = None;
                self.constants_message = None;
            }
        }
    }

    /// Select a built-in backend and reset its catalog configuration. Custom
    /// manifests must be applied with [`Self::set_active_manifest`].
    pub fn set_active_backend(&mut self, backend: BackendId) {
        let registry = builtin_registry();
        if let Some(manifest) = registry.get(backend) {
            self.apply_active_manifest(manifest);
        } else {
            self.active_backend = backend;
            self.active_display_name = backend.display_name().to_string();
            self.active_capabilities = BackendCapabilities::for_backend(backend);
            self.active_catalog_kind = CatalogKind::None;
            self.inline_catalog = None;
        }
        self.invalidate_formula_workbench_for_backend_switch();
        self.reset_constants_for_backend_switch();
    }

    /// Select a manifest-defined backend and its `[catalog]` kind/capabilities.
    /// Stale catalog rows from the previous backend are cleared immediately.
    pub fn set_active_manifest(&mut self, manifest: &BackendManifest) {
        self.apply_active_manifest(manifest);
        self.invalidate_formula_workbench_for_backend_switch();
        self.reset_constants_for_backend_switch();
    }

    fn invalidate_formula_workbench_for_backend_switch(&mut self) {
        if let Some(session) = self.formula_workbench.as_mut() {
            let was_pending = matches!(
                session.state.status,
                crate::formulas::WorkbenchStatus::Pending
            );
            session.state.invalidate();
            session.state.status = if was_pending {
                crate::formulas::WorkbenchStatus::Error(
                    "Formula calculation cancelled: backend changed; select a supported backend and try again."
                        .to_string(),
                )
            } else {
                crate::formulas::WorkbenchStatus::Idle
            };
        }
    }

    /// Apply one completed or failed synthetic workbench calculation.
    pub fn apply_formula_workbench_success(
        &mut self,
        formula_id: &str,
        token: u64,
        text: String,
        latex: Option<String>,
    ) -> bool {
        let Some(session) = self.formula_workbench.as_mut() else {
            return false;
        };
        if session.formula_id != formula_id {
            return false;
        }
        session.state.set_success(token, text, latex)
    }

    pub fn apply_formula_workbench_error(
        &mut self,
        formula_id: &str,
        token: u64,
        message: String,
    ) -> bool {
        let Some(session) = self.formula_workbench.as_mut() else {
            return false;
        };
        if session.formula_id != formula_id {
            return false;
        }
        session.state.set_error(token, message)
    }

    fn apply_active_manifest(&mut self, manifest: &BackendManifest) {
        let id = manifest.backend_id().unwrap_or(self.active_backend);
        self.active_backend = id;
        self.active_display_name = manifest.backend.display_name.clone();
        self.active_capabilities = manifest.capabilities.to_backend_capabilities(id);
        let kind = manifest
            .catalog
            .as_ref()
            .map(|catalog| catalog.kind)
            .unwrap_or(CatalogKind::None);
        self.active_catalog_kind = kind;
        self.inline_catalog = matches!(kind, CatalogKind::Inline | CatalogKind::External)
            .then(|| ConstantsCatalog::manifest_catalog(manifest));
    }

    /// Active backend display name from manifest metadata (raw id fallback).
    pub fn active_display_name(&self) -> &str {
        &self.active_display_name
    }

    /// Active backend capability table from manifest metadata.
    pub fn active_capabilities(&self) -> BackendCapabilities {
        self.active_capabilities
    }

    /// Active backend `[catalog]` kind from manifest metadata.
    pub fn active_catalog_kind(&self) -> CatalogKind {
        self.active_catalog_kind
    }

    /// Constants tab/picker support: a `none` catalog or unsupported
    /// capability disables the catalog even for stale worker responses.
    pub fn constants_supported(&self) -> bool {
        match self.active_catalog_kind {
            CatalogKind::None => false,
            CatalogKind::Inline | CatalogKind::External => true,
            CatalogKind::Worker | CatalogKind::Qalculate => self
                .active_capabilities
                .supports(BackendFeature::PhysicalConstants),
        }
    }

    pub fn constants_unavailable_message(&self) -> String {
        if self.active_catalog_kind == CatalogKind::None {
            format!(
                "Physical constants are unavailable in the {} backend; select SageMath in Settings for physical constants.",
                self.active_display_name
            )
        } else {
            self.active_capabilities
                .unsupported_message_with_backend_name(
                    BackendFeature::PhysicalConstants,
                    &self.active_display_name,
                )
        }
    }

    fn unsupported_constants_catalog(&self, message: String) -> ConstantsCatalog {
        ConstantsCatalog {
            available: false,
            codata: None,
            entries: Vec::new(),
            error: Some(message),
        }
    }

    fn inline_catalog_or_empty(&self) -> ConstantsCatalog {
        self.inline_catalog
            .clone()
            .unwrap_or_else(|| ConstantsCatalog {
                available: false,
                codata: None,
                entries: Vec::new(),
                error: Some(format!(
                    "{} manifest catalog is not available",
                    self.active_display_name
                )),
            })
    }

    pub fn set_constants_outcome(&mut self, outcome: Result<ConstantsCatalog, String>) {
        match self.active_catalog_kind {
            CatalogKind::Qalculate => {
                match outcome {
                    Ok(_) => {
                        self.constants_catalog = ConstantsCatalog::static_qalculate_catalog();
                        self.constants_status = ConstantsLoadState::Ready;
                    }
                    Err(message) => {
                        let mut catalog = ConstantsCatalog::static_qalculate_catalog();
                        catalog.error = Some(message.clone());
                        self.constants_catalog = catalog;
                        self.constants_status = ConstantsLoadState::Error(message);
                    }
                }
                self.invalidate_constants_cache();
                return;
            }
            CatalogKind::Inline | CatalogKind::External => {
                let mut catalog = self.inline_catalog_or_empty();
                match outcome {
                    Ok(_) => {
                        catalog.available = true;
                        catalog.error = None;
                        self.constants_catalog = catalog;
                        self.constants_status = ConstantsLoadState::Ready;
                    }
                    Err(message) => {
                        catalog.available = false;
                        catalog.error = Some(message.clone());
                        self.constants_catalog = catalog;
                        self.constants_status = ConstantsLoadState::Error(message);
                    }
                }
                self.invalidate_constants_cache();
                return;
            }
            CatalogKind::None => {
                let fallback = self.constants_unavailable_message();
                match outcome {
                    Ok(catalog) => {
                        let message = catalog
                            .error
                            .clone()
                            .filter(|message| !message.trim().is_empty())
                            .unwrap_or(fallback);
                        self.constants_catalog =
                            self.unsupported_constants_catalog(message.clone());
                        self.constants_status = ConstantsLoadState::Unavailable(message);
                    }
                    Err(message) => {
                        self.constants_catalog =
                            self.unsupported_constants_catalog(message.clone());
                        self.constants_status = ConstantsLoadState::Error(message);
                    }
                }
                self.invalidate_constants_cache();
                return;
            }
            CatalogKind::Worker => {}
        }
        if !self.constants_supported() {
            let fallback = self.constants_unavailable_message();
            match outcome {
                Ok(catalog) => {
                    let message = catalog
                        .error
                        .clone()
                        .filter(|message| !message.trim().is_empty())
                        .unwrap_or(fallback);
                    self.constants_catalog = self.unsupported_constants_catalog(message.clone());
                    self.constants_status = ConstantsLoadState::Unavailable(message);
                }
                Err(message) => {
                    self.constants_catalog = self.unsupported_constants_catalog(message.clone());
                    self.constants_status = ConstantsLoadState::Error(message);
                }
            }
            self.invalidate_constants_cache();
            return;
        }
        match outcome {
            Ok(mut catalog) => {
                if catalog.available {
                    self.constants_status = ConstantsLoadState::Ready;
                } else {
                    let message = catalog
                        .error
                        .clone()
                        .filter(|message| !message.trim().is_empty())
                        .unwrap_or_else(|| UNAVAILABLE_SCIPY_MESSAGE.to_string());
                    catalog.error = Some(message.clone());
                    self.constants_status = ConstantsLoadState::Unavailable(message);
                }
                self.constants_catalog = catalog;
            }
            Err(message) => {
                self.constants_catalog = ConstantsCatalog {
                    available: false,
                    codata: None,
                    entries: ConstantsCatalog::static_sage_entries(),
                    error: Some(message.clone()),
                };
                self.constants_status = ConstantsLoadState::Error(message);
            }
        }
        self.invalidate_constants_cache();
    }

    /// Invalidate runtime SciPy entries when the bridge restarts while keeping
    /// the static Sage constants available and marked as loading. Backends
    /// without a physical constants catalog stay empty/unavailable instead.
    pub fn reset_constants_for_restart(&mut self) {
        match self.active_catalog_kind {
            CatalogKind::Qalculate => {
                self.constants_catalog = ConstantsCatalog::static_qalculate_catalog();
                self.constants_status = ConstantsLoadState::Ready;
            }
            CatalogKind::Inline | CatalogKind::External => {
                let mut catalog = self.inline_catalog_or_empty();
                catalog.available = true;
                catalog.error = None;
                self.constants_catalog = catalog;
                self.constants_status = ConstantsLoadState::Ready;
            }
            CatalogKind::None => {
                let message = self.constants_unavailable_message();
                self.constants_catalog = self.unsupported_constants_catalog(message.clone());
                self.constants_status = ConstantsLoadState::Unavailable(message);
            }
            CatalogKind::Worker => {
                if self.constants_supported() {
                    self.constants_catalog = static_sage_catalog();
                    self.constants_status = ConstantsLoadState::Loading;
                } else {
                    let message = self.constants_unavailable_message();
                    self.constants_catalog = self.unsupported_constants_catalog(message.clone());
                    self.constants_status = ConstantsLoadState::Unavailable(message);
                }
            }
        }
        if let Some(source) = self.constants_source.as_ref() {
            let source_present = self
                .constants_catalog
                .entries
                .iter()
                .any(|entry| entry.source == *source);
            if !source_present {
                self.constants_source = None;
            }
        }
        self.constants_message = None;
        self.invalidate_constants_cache();
    }

    /// Clear any runtime catalog from the previous backend and show the static
    /// fallback while the newly selected backend loads its own catalog.
    pub fn reset_constants_for_backend_switch(&mut self) {
        self.reset_constants_for_restart();
    }

    /// Surface a bridge-level error (for example interpreter discovery or
    /// worker crash) while keeping static constants usable. Backends without
    /// a constants catalog never inject stale Sage entries.
    pub fn set_constants_bridge_error(&mut self, message: String) {
        let entries = match self.active_catalog_kind {
            CatalogKind::Qalculate => ConstantsCatalog::qalculate_entries(),
            CatalogKind::Inline | CatalogKind::External => self.inline_catalog_or_empty().entries,
            CatalogKind::Worker if self.constants_supported() => {
                ConstantsCatalog::static_sage_entries()
            }
            CatalogKind::Worker | CatalogKind::None => Vec::new(),
        };
        self.constants_catalog = ConstantsCatalog {
            available: false,
            codata: None,
            entries,
            error: Some(message.clone()),
        };
        self.constants_status = ConstantsLoadState::Error(message);
        self.invalidate_constants_cache();
    }

    /// Mark an explicit refresh as in flight while keeping any loaded entries
    /// visible until the new catalog result arrives.
    pub fn mark_constants_refreshing(&mut self) {
        self.constants_status = ConstantsLoadState::Loading;
        self.constants_message = None;
    }

    fn bump_formula_token(token: u64) -> u64 {
        let next = token.wrapping_add(1);
        if next == 0 {
            1
        } else {
            next
        }
    }

    fn remember_formula_workbench_token(&mut self) {
        if let Some(session) = self.formula_workbench.as_ref() {
            self.formula_token_floor = self.formula_token_floor.max(session.state.request_token);
        }
    }

    /// Drop the active workbench session while preserving its last request
    /// token so later sessions can never reuse it.
    pub(crate) fn clear_formula_workbench(&mut self) {
        self.remember_formula_workbench_token();
        self.formula_workbench = None;
    }

    /// Create the workbench session for `formula_id` with a request token above
    /// every token issued by earlier sessions, including reselecting the same
    /// formula.
    pub(crate) fn start_formula_workbench_session(
        &mut self,
        formula_id: String,
        spec: crate::formulas::FormulaWorkbenchSpec,
    ) {
        let mut session = FormulaWorkbenchSession::new(formula_id, spec);
        session.state.request_token = Self::bump_formula_token(self.formula_token_floor);
        self.formula_workbench = Some(session);
    }

    pub fn select_formula(&mut self, id: &str) -> bool {
        if self.lookup_formula(id).is_none() {
            return false;
        }
        self.selected_formula_id = Some(id.to_string());
        self.clear_formula_workbench();
        self.pending_delete_formula_id = None;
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
        self.pending_delete_formula_id = None;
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
            self.clear_formula_workbench();
            self.pending_delete_formula_id = None;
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
                self.clear_formula_workbench();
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

    /// Ask for confirmation before deleting a custom formula. Built-in
    /// formulas always return `false` and never become pending deletion.
    pub fn request_delete_formula(&mut self, id: &str) -> bool {
        if !self.store.is_custom(id) {
            if self.lookup_formula(id).is_some() {
                self.status_message =
                    Some("Built-in formulas are read-only and cannot be deleted.".to_string());
            }
            return false;
        }
        self.pending_delete_formula_id = Some(id.to_string());
        true
    }

    pub fn cancel_delete_formula(&mut self) {
        self.pending_delete_formula_id = None;
    }

    pub fn confirm_delete_formula(&mut self) -> bool {
        let Some(id) = self.pending_delete_formula_id.take() else {
            return false;
        };
        self.delete_formula(&id)
    }

    pub fn delete_formula(&mut self, id: &str) -> bool {
        if self.pending_delete_formula_id.as_deref() == Some(id) {
            self.pending_delete_formula_id = None;
        }
        let title = self
            .lookup_formula(id)
            .map(|formula| formula.title.clone())
            .unwrap_or_default();
        match self.store.delete_custom(&self.config_dir, id) {
            Ok(()) => {
                if self.selected_formula_id.as_deref() == Some(id) {
                    self.selected_formula_id = None;
                    self.clear_formula_workbench();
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
