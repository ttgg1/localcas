mod assist_popup;
mod branding;
mod browser;
mod chrome;
mod desk;
pub mod discovery;
mod export;
mod formula_integration;
pub mod help_panel;
pub mod input;
mod inspect_integration;
mod inspect_panel;
mod paths;
mod plot_image_resize;
mod plot_integration;
pub mod plot_window;
mod preview;
mod rail;
mod result_cache;
mod result_card;
mod result_unit_picker;
pub mod scheme;
mod state;
pub mod tour;
mod typst;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

use crate::assist::{usage_path_in, AssistPopup, AssistRow, UsageStore};
use crate::cas::{
    BackendCapabilities, BackendEvent, BackendFeature, BackendHandle, BackendId, BackendManifest,
    BackendRegistry, BackendStatus, LoweredCalculation,
};
use crate::mathlang::diagnostics::Diagnostic;
use crate::mathlang::CompiledCalculation;
use crate::plot::{PlotData, PlotWindows};
use crate::render::MathRenderer;
#[cfg(test)]
use crate::sage::{BridgeEvent, BridgeHandle, BridgeStatus};
use discovery::normalize_override_exe;
pub use discovery::{BackendAvailability, DiscoveryManager, DiscoveryProbe, DiscoveryRequest};
use formula_integration::{FormulaCalculationRoute, FORMULA_REQUEST_ID_BASE};
use inspect_integration::{InspectRoute, InspectUiState, INSPECT_REQUEST_ID_BASE};
use plot_integration::{ResampleRoute, RESAMPLE_REQUEST_ID_BASE};
use result_cache::{ResultCache, ResultCacheKey};
use typst::TypstManager;

pub use browser::{
    load_guide_example_action, BrowserAction, BrowserState, BrowserTab, ConstantCopyPayloads,
    ConstantsLoadState, FormulaEditor, GuideSectionSelection,
};
#[cfg(test)]
use chrome::HEADER_MARK_SIZE;
pub use chrome::{status_detail, status_text, status_text_for_backend};
pub use export::{
    has_exportable_history, resolve_downloads_dir, resolve_latex_preamble, resolve_typst_template,
    ExportManager, ExportOutputConfig, ExportRequest, BUNDLED_TYPST_TEMPLATE,
    DEFAULT_LATEX_PREAMBLE, DEFAULT_TYPST_PROGRAM, TYPST_TEMPLATE_MARKER,
};
pub use help_panel::{
    backend_support_note, backend_support_note_with, compact_meta_line, context_key_for,
    context_key_for_with_prefix, current_word, help_panel_with_backend_metadata,
    help_panel_with_backend_metadata_and_note, insert_template, replace_completion,
    session_var_names, split_primary_examples, HelpActions, HelpContext, HelpDetailsState,
};
pub use input::recall_history;
pub use paths::{cache_dir, config_dir, data_dir};
pub use plot_image_resize::{PlotImageResize, PlotImageResizes};
pub use result_unit_picker::ResultUnitPickerState;
use scheme::{all_schemes, apply_visuals, math_style, plot_style, scheme_by_id, ColorScheme};
pub use state::ExportFormat;
pub use state::{
    load_history, load_settings, outcome_from_result, outcome_from_result_for_backend,
    outcome_from_result_for_backend_with_error_label, outcome_from_result_with_background,
    save_history, save_settings, selected_entry, HistoryEntry, LayoutMode, Outcome, Session,
    Settings, HISTORY_CAP,
};

/// Spawn function injected into the app (real manifest runtime or a test fake).
pub(super) type BackendFactory =
    Arc<dyn for<'a> Fn(BackendId, &'a BTreeMap<String, String>) -> BackendHandle + Send + Sync>;

fn manifest_unavailable_message(backend: BackendId) -> String {
    format!(
        "backend `{}` is not available in loaded manifests; check Settings or remove it from settings.json",
        backend.as_str()
    )
}

fn production_discovery_probe(registry: Arc<BackendRegistry>) -> DiscoveryProbe {
    Arc::new(move |backend, override_exe| {
        let Some(manifest) = registry.get(backend) else {
            return Err(manifest_unavailable_message(backend));
        };
        crate::cas::probe_manifest(manifest, override_exe.as_deref())
    })
}

fn discovery_entries(
    registry: &BackendRegistry,
    overrides: &BTreeMap<String, String>,
) -> Vec<(BackendId, Option<String>)> {
    registry
        .manifests()
        .into_iter()
        .filter_map(|manifest| {
            let id = manifest.backend_id()?;
            let override_exe = if crate::cas::manifest_uses_override(manifest) {
                normalize_override_exe(
                    overrides
                        .get(&manifest.backend.override_key)
                        .map(String::as_str),
                )
            } else {
                None
            };
            Some((id, override_exe))
        })
        .collect()
}

fn availability_from_status(status: &BackendStatus) -> BackendAvailability {
    match status {
        BackendStatus::Starting | BackendStatus::Restarting => BackendAvailability::Checking,
        BackendStatus::Ready { version } => {
            let version = normalize_override_exe(Some(version.as_str()));
            BackendAvailability::Available {
                version,
                detail: None,
            }
        }
        BackendStatus::Error(message) => BackendAvailability::Unavailable {
            message: message.clone(),
        },
    }
}

fn spawn_manifest_backend(
    registry: &BackendRegistry,
    backend: BackendId,
    overrides: &BTreeMap<String, String>,
    plot_dir: PathBuf,
    notify: Arc<dyn Fn() + Send + Sync>,
) -> BackendHandle {
    let Some(manifest) = registry.get(backend) else {
        return BackendHandle::spawn_error(backend, manifest_unavailable_message(backend));
    };
    let override_exe = if crate::cas::manifest_uses_override(manifest) {
        overrides.get(&manifest.backend.override_key).cloned()
    } else {
        None
    };
    let manifest_dir = registry
        .manifest_source(backend)
        .and_then(std::path::Path::parent);
    match BackendHandle::spawn_manifest(manifest, manifest_dir, override_exe, plot_dir, notify) {
        Ok(handle) => handle,
        Err(message) => BackendHandle::spawn_error(backend, message),
    }
}

pub(super) use crate::cas::{compiled_from_lowered, lower_input_for_backend};

pub type PlotTextures = HashMap<(PathBuf, [u8; 3]), Result<egui::TextureHandle, String>>;

/// Below this content width Help auto-collapses unless the user explicitly
/// toggles it open; an explicit narrow open presents Help as an overlay drawer.
pub const HELP_AUTO_COLLAPSE_WIDTH: f32 = 900.0;

/// Maximum outer width of the narrow Help overlay drawer, and its margin from
/// the content edges.
pub const HELP_DRAWER_MAX_WIDTH: f32 = 340.0;
pub const HELP_DRAWER_MARGIN: f32 = 8.0;

/// Minimum width reserved for the Calculator desk center column while Help or
/// History panels are visible.
pub const DESK_CENTER_MIN_WIDTH: f32 = 360.0;
pub const DESK_HISTORY_MIN_WIDTH: f32 = 180.0;
pub const DESK_HELP_MIN_WIDTH: f32 = 220.0;

/// How the visible Help panel is presented at the current content width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpPresentation {
    Hidden,
    Docked,
    /// Non-modal overlay drawer used below `HELP_AUTO_COLLAPSE_WIDTH` so Help
    /// never squeezes the center column in narrow Rail or Desk layouts.
    Drawer,
}

pub fn help_panel_visible(
    help_open: bool,
    available_width: f32,
    explicit_narrow_open: bool,
) -> bool {
    help_open && (explicit_narrow_open || available_width >= HELP_AUTO_COLLAPSE_WIDTH)
}

/// Resolve whether Help is hidden, docked as a side panel, or shown as the
/// narrow overlay drawer. The drawer only appears when Help is actually
/// visible (an explicit narrow open or a narrow window with `help_open`).
pub fn help_presentation(
    help_open: bool,
    available_width: f32,
    explicit_narrow_open: bool,
) -> HelpPresentation {
    if !help_panel_visible(help_open, available_width, explicit_narrow_open) {
        HelpPresentation::Hidden
    } else if available_width < HELP_AUTO_COLLAPSE_WIDTH {
        HelpPresentation::Drawer
    } else {
        HelpPresentation::Docked
    }
}

/// Outer width of the narrow Help drawer, bounded to the available width.
pub fn help_drawer_width(available_width: f32) -> f32 {
    let usable = (available_width - 2.0 * HELP_DRAWER_MARGIN).max(1.0);
    usable.min(HELP_DRAWER_MAX_WIDTH)
}

pub fn toggle_help_state(
    help_open: bool,
    explicit_narrow_open: bool,
    available_width: f32,
) -> (bool, bool) {
    let visible = help_panel_visible(help_open, available_width, explicit_narrow_open);
    let narrow = available_width < HELP_AUTO_COLLAPSE_WIDTH;
    if visible {
        (false, false)
    } else {
        (true, narrow)
    }
}

pub fn run() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("localcas")
        .with_inner_size([1100.0, 760.0])
        .with_min_inner_size([720.0, 520.0]);
    if let Some(icon) = branding::window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "localcas",
        options,
        Box::new(|cc| Ok(Box::new(LocalCasApp::new(cc)))),
    )
}

pub struct LocalCasApp {
    pub settings: Settings,
    pub settings_open: bool,
    settings_focus_pending: bool,
    settings_modal_was_open: bool,
    pub settings_layout: LayoutMode,
    pub settings_scheme: String,
    pub settings_backend: BackendId,
    pub settings_overrides: BTreeMap<String, String>,
    pub settings_pandoc: String,
    pub settings_export_format: ExportFormat,
    pub settings_export_typst_template: String,
    pub settings_export_latex_preamble: String,
    pub settings_export_clean: bool,
    pub settings_error: Option<String>,
    pub export: ExportManager,
    pub export_output: ExportOutputConfig,
    pub config_dir: PathBuf,
    pub session: Session,
    session_revision: u64,
    result_cache: ResultCache,
    pending_result_keys: HashMap<u64, ResultCacheKey>,
    pub input: String,
    pub diagnostics: Vec<Diagnostic>,
    pub diagnostic_submitted: bool,
    pub compiled_input: Option<(String, Result<CompiledCalculation, Vec<Diagnostic>>)>,
    pub assist_popup: Option<AssistPopup>,
    pub usage: UsageStore,
    pub result_unit_picker: Option<ResultUnitPickerState>,
    pub pending_cursor: Option<usize>,
    pub(crate) last_cursor_byte: usize,
    pub(crate) usage_clock: Option<u64>,
    pub(crate) settings_usage_status: Option<String>,
    pub logo_texture: Option<egui::TextureHandle>,
    pub header_mark_texture: Option<egui::TextureHandle>,
    pub renderer: MathRenderer,
    pub render_generation: u64,
    pub last_scheme_id: String,
    pub registry: Arc<BackendRegistry>,
    pub backend_factory: BackendFactory,
    pub discovery_probe: DiscoveryProbe,
    pub discovery: DiscoveryManager,
    pub active_backend: BackendId,
    pub bridge: BackendHandle,
    pub typst: TypstManager,
    pub status: BackendStatus,
    pub plot_textures: PlotTextures,
    pub plot_image_resizes: PlotImageResizes,
    pub plot_dir: PathBuf,
    pub pending_plot_backgrounds: HashMap<u64, [u8; 3]>,
    pub plot_windows: PlotWindows,
    pub(crate) plot_data_cache: HashMap<u64, PlotData>,
    pub(crate) plot_resample_routes: HashMap<u64, ResampleRoute>,
    pub(crate) next_plot_resample_id: u64,
    pub(crate) plot_clock_ms: Option<u64>,
    pub(crate) formula_calculation_routes: HashMap<u64, FormulaCalculationRoute>,
    pub(crate) next_formula_request_id: u64,
    pub(crate) inspect: InspectUiState,
    pub(crate) inspect_routes: HashMap<u64, InspectRoute>,
    pub(crate) next_inspect_request_id: u64,
    pub history_cursor: Option<usize>,
    pub help_open: bool,
    pub help_explicit_narrow: bool,
    pub help_details: HelpDetailsState,
    pub focus_input: bool,
    pub replay_warning: Option<String>,
    pub browser: BrowserState,
    pub tour: tour::TourState,
    pub tour_layout: LayoutMode,
    pub tour_targets: tour::TourTargets,
    pub tour_callout_size: egui::Vec2,
}

impl LocalCasApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let config_dir = config_dir();
        let usage = UsageStore::load(&usage_path_in(&config_dir));
        let settings = load_settings(&config_dir);
        let registry = Arc::new(
            BackendRegistry::load_from_config_dir(&config_dir)
                .expect("canonical built-in manifests must remain valid"),
        );
        let settings_overrides = settings.effective_overrides();
        let settings_layout = settings.layout;
        let settings_scheme = settings.color_scheme.clone();
        let settings_backend = settings.backend;
        let settings_pandoc = settings.pandoc.clone().unwrap_or_default();
        let settings_export_format = settings.export_format;
        let settings_export_typst_template =
            settings.export_typst_template.clone().unwrap_or_default();
        let settings_export_latex_preamble =
            settings.export_latex_preamble.clone().unwrap_or_default();
        let settings_export_clean = settings.export_clean;
        let export_output = ExportOutputConfig::from_env();
        let plot_dir = cache_dir().join("plots");
        let _ = std::fs::create_dir_all(&plot_dir);

        // Start the selected backend worker as early as possible so its
        // discovery/probe, worker import, and handshake overlap the remaining
        // startup work (history load, renderer setup, browser/texture init).
        let repaint_ctx = cc.egui_ctx.clone();
        let notify: Arc<dyn Fn() + Send + Sync> = Arc::new(move || repaint_ctx.request_repaint());
        let backend_factory: BackendFactory = {
            let plot_dir = plot_dir.clone();
            let notify = notify.clone();
            let registry = registry.clone();
            Arc::new(move |id, overrides| {
                spawn_manifest_backend(&registry, id, overrides, plot_dir.clone(), notify.clone())
            })
        };
        let discovery_probe = production_discovery_probe(registry.clone());
        let bridge = (backend_factory)(settings.backend, &settings_overrides);

        let session = Session::new(load_history(&data_dir()));

        // Apply the persisted scheme before the first frame.
        let initial_scheme = scheme_by_id(&settings.color_scheme);
        apply_visuals(&cc.egui_ctx, &initial_scheme);
        let mut renderer = MathRenderer::new(&cc.egui_ctx);
        renderer.set_generation(1);

        let mut discovery = DiscoveryManager::with_wake(discovery_probe.clone(), Some(notify));
        discovery.refresh(&discovery_entries(&registry, &settings_overrides));
        let mut typst = TypstManager::new();
        typst.set_pandoc(settings.pandoc.clone());
        let mut browser = BrowserState::new(config_dir.clone());
        browser.set_pandoc(settings.pandoc.clone());
        if let Some(manifest) = registry.get(settings.backend) {
            browser.set_active_manifest(manifest);
        } else {
            browser.set_active_backend(settings.backend);
        }
        let logo_texture = branding::load_logo_texture(&cc.egui_ctx).ok();
        let header_mark_texture = branding::load_header_mark_texture(&cc.egui_ctx).ok();
        let tour = if tour::should_auto_start(&settings) {
            let mut state = tour::TourState::default();
            state.start();
            state
        } else {
            tour::TourState::default()
        };

        Self {
            settings,
            settings_open: false,
            settings_focus_pending: false,
            settings_modal_was_open: false,
            settings_layout,
            settings_scheme,
            settings_backend,
            settings_overrides,
            settings_pandoc,
            settings_export_format,
            settings_export_typst_template,
            settings_export_latex_preamble,
            settings_export_clean,
            settings_error: None,
            export: ExportManager::new(),
            export_output,
            config_dir,
            session,
            session_revision: 0,
            result_cache: ResultCache::new(),
            pending_result_keys: HashMap::new(),
            input: String::new(),
            diagnostics: Vec::new(),
            diagnostic_submitted: false,
            compiled_input: None,
            assist_popup: None,
            usage,
            result_unit_picker: None,
            pending_cursor: None,
            last_cursor_byte: 0,
            usage_clock: None,
            settings_usage_status: None,
            logo_texture,
            header_mark_texture,
            renderer,
            render_generation: 1,
            last_scheme_id: initial_scheme.id.to_string(),
            registry,
            backend_factory,
            discovery_probe,
            discovery,
            active_backend: settings_backend,
            bridge,
            typst,
            status: BackendStatus::Starting,
            plot_textures: HashMap::new(),
            plot_image_resizes: PlotImageResizes::new(),
            plot_dir,
            pending_plot_backgrounds: HashMap::new(),
            plot_windows: PlotWindows::new(),
            plot_data_cache: HashMap::new(),
            plot_resample_routes: HashMap::new(),
            next_plot_resample_id: RESAMPLE_REQUEST_ID_BASE,
            plot_clock_ms: None,
            formula_calculation_routes: HashMap::new(),
            next_formula_request_id: FORMULA_REQUEST_ID_BASE,
            inspect: InspectUiState::default(),
            inspect_routes: HashMap::new(),
            next_inspect_request_id: INSPECT_REQUEST_ID_BASE,
            history_cursor: None,
            help_open: true,
            help_explicit_narrow: false,
            help_details: HelpDetailsState::default(),
            focus_input: true,
            replay_warning: None,
            browser,
            tour,
            tour_layout: settings_layout,
            tour_targets: HashMap::new(),
            tour_callout_size: tour::default_callout_size(),
        }
    }

    #[cfg(test)]
    fn fake_discovery_probe() -> DiscoveryProbe {
        Arc::new(|id: BackendId, override_exe: Option<String>| {
            let suffix = override_exe
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(|value| format!(" ({value})"))
                .unwrap_or_default();
            Ok(crate::cas::ManifestProbe {
                version: Some(format!("{} 1.0{suffix}", id.display_name())),
                detail: Some(format!("fake discovery for {}", id.as_str())),
            })
        })
    }

    #[cfg(test)]
    fn test_app(ctx: &egui::Context) -> Self {
        Self::test_app_with_probe(ctx, Self::fake_discovery_probe())
    }

    #[cfg(test)]
    fn test_app_in_dir(ctx: &egui::Context, test_export_dir: PathBuf) -> Self {
        Self::test_app_with_probe_in_dir(ctx, Self::fake_discovery_probe(), test_export_dir)
    }

    #[cfg(test)]
    fn test_app_with_probe(ctx: &egui::Context, discovery_probe: DiscoveryProbe) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let test_export_dir = std::env::temp_dir().join(format!(
            "localcas-app-test-export-{}-{}",
            std::process::id(),
            nanos
        ));
        Self::test_app_with_probe_in_dir(ctx, discovery_probe, test_export_dir)
    }

    #[cfg(test)]
    fn test_app_with_probe_in_dir(
        ctx: &egui::Context,
        discovery_probe: DiscoveryProbe,
        test_export_dir: PathBuf,
    ) -> Self {
        let settings = Settings {
            tour_completed: true,
            ..Default::default()
        };
        let settings_export_format = settings.export_format;
        let settings_export_clean = settings.export_clean;
        let test_config_dir = test_export_dir.join("config");
        let usage = UsageStore::load(&usage_path_in(&test_config_dir));
        let initial_scheme = scheme_by_id(&settings.color_scheme);
        apply_visuals(ctx, &initial_scheme);
        let mut renderer = MathRenderer::new(ctx);
        renderer.set_generation(1);
        let registry = Arc::new(
            BackendRegistry::builtins().expect("canonical built-in manifests must remain valid"),
        );
        let settings_overrides = BTreeMap::new();
        let backend_factory: BackendFactory =
            Arc::new(|id: BackendId, _overrides: &BTreeMap<String, String>| {
                BackendHandle::fake(crate::cas::fake::FakeConfig::new(id)).0
            });
        let bridge = (backend_factory)(BackendId::Sage, &settings_overrides);
        let mut browser = BrowserState::new(test_config_dir.clone());
        if let Some(manifest) = registry.get(BackendId::Sage) {
            browser.set_active_manifest(manifest);
        }
        let wake_ctx = ctx.clone();
        let mut app = Self {
            settings,
            settings_open: false,
            settings_focus_pending: false,
            settings_modal_was_open: false,
            settings_layout: LayoutMode::Rail,
            settings_scheme: initial_scheme.id.to_string(),
            settings_backend: BackendId::Sage,
            settings_overrides,
            settings_pandoc: String::new(),
            settings_export_format,
            settings_export_typst_template: String::new(),
            settings_export_latex_preamble: String::new(),
            settings_export_clean,
            settings_error: None,
            export: ExportManager::new(),
            export_output: ExportOutputConfig {
                downloads_dir: Some(test_export_dir.join("downloads")),
                fallback_dir: test_export_dir.join("data"),
                timestamp_override: Some(4242),
            },
            config_dir: test_config_dir.clone(),
            session: Session::new(Vec::new()),
            session_revision: 0,
            result_cache: ResultCache::new(),
            pending_result_keys: HashMap::new(),
            input: String::new(),
            diagnostics: Vec::new(),
            diagnostic_submitted: false,
            compiled_input: None,
            assist_popup: None,
            usage,
            result_unit_picker: None,
            pending_cursor: None,
            last_cursor_byte: 0,
            usage_clock: None,
            settings_usage_status: None,
            logo_texture: branding::load_logo_texture(ctx).ok(),
            header_mark_texture: branding::load_header_mark_texture(ctx).ok(),
            renderer,
            render_generation: 1,
            last_scheme_id: initial_scheme.id.to_string(),
            registry,
            backend_factory,
            discovery_probe: discovery_probe.clone(),
            discovery: DiscoveryManager::with_wake(
                discovery_probe,
                Some(Arc::new(move || wake_ctx.request_repaint())),
            ),
            active_backend: BackendId::Sage,
            bridge,
            typst: TypstManager::new(),
            status: BackendStatus::Starting,
            plot_textures: HashMap::new(),
            plot_image_resizes: PlotImageResizes::new(),
            plot_dir: PathBuf::from("/nonexistent/localcas-test-plots"),
            pending_plot_backgrounds: HashMap::new(),
            plot_windows: PlotWindows::new(),
            plot_data_cache: HashMap::new(),
            plot_resample_routes: HashMap::new(),
            next_plot_resample_id: RESAMPLE_REQUEST_ID_BASE,
            plot_clock_ms: None,
            formula_calculation_routes: HashMap::new(),
            next_formula_request_id: FORMULA_REQUEST_ID_BASE,
            inspect: InspectUiState::default(),
            inspect_routes: HashMap::new(),
            next_inspect_request_id: INSPECT_REQUEST_ID_BASE,
            history_cursor: None,
            help_open: true,
            help_explicit_narrow: false,
            help_details: HelpDetailsState::default(),
            focus_input: true,
            replay_warning: None,
            browser,
            tour: tour::TourState::default(),
            tour_layout: LayoutMode::Rail,
            tour_targets: HashMap::new(),
            tour_callout_size: tour::default_callout_size(),
        };
        app.refresh_discovery();
        app
    }

    pub(super) fn start_tour(&mut self, ctx: &egui::Context) {
        self.tour.start();
        self.tour_layout = self.settings.layout;
        self.tour_callout_size = tour::default_callout_size();
        self.focus_input = true;
        ctx.request_repaint();
    }

    fn sync_tour_layout(&mut self) {
        let layout = self.settings.layout;
        if self.tour_layout != layout {
            self.tour_layout = layout;
            self.tour.clamp(tour::steps_for_layout(layout).len());
        }
    }

    fn save_tour_completed(&mut self) {
        let config_dir = self.config_dir.clone();
        match tour::persist_tour_completed(&mut self.settings, &config_dir) {
            Ok(()) => self.settings_error = None,
            Err(err) => {
                self.settings_error = Some(format!("Could not save settings: {err}"));
            }
        }
    }

    fn restore_editor_focus_after_tour(&mut self, ctx: &egui::Context) {
        if self.settings_open {
            return;
        }
        self.focus_input = true;
        ctx.memory_mut(|memory| memory.request_focus(input::input_id()));
    }

    fn apply_tour_overlay_result(&mut self, ctx: &egui::Context, result: tour::TourOverlayResult) {
        if result.try_demo {
            self.apply_example(tour::TOUR_DEMO_INPUT);
        }
        if result.changed_state() {
            self.restore_editor_focus_after_tour(ctx);
            ctx.request_repaint();
        }
        if result.completed {
            self.save_tour_completed();
        }
    }

    pub(super) fn start_export(&mut self, ctx: &egui::Context) {
        if !has_exportable_history(&self.session.entries) || self.export.is_running() {
            return;
        }
        let request =
            ExportRequest::from_settings(&self.session, &self.settings, self.export_output.clone());
        self.export
            .start_with_registry(ctx, request, self.registry.clone());
    }

    fn toggle_help(&mut self, available_width: f32) {
        let (open, explicit) =
            toggle_help_state(self.help_open, self.help_explicit_narrow, available_width);
        self.help_open = open;
        self.help_explicit_narrow = explicit;
    }

    /// Handle Esc/F1/Ctrl+,/Ctrl+Shift+L for the current input pass.
    fn handle_global_shortcuts(&mut self, ctx: &egui::Context) -> f32 {
        let available_width = ctx.content_rect().width();
        if available_width >= HELP_AUTO_COLLAPSE_WIDTH {
            self.help_explicit_narrow = false;
        }
        if tour::consume_escape(ctx, &mut self.tour) {
            self.save_tour_completed();
            self.restore_editor_focus_after_tour(ctx);
            ctx.request_repaint();
        }
        if !self.settings_open
            && self.inspect.open
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.close_inspect(ctx);
        }
        if !self.settings_open {
            let tour_result = tour::consume_shortcuts(ctx, &mut self.tour, self.settings.layout);
            self.apply_tour_overlay_result(ctx, tour_result);
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::F1)) {
            self.toggle_help(available_width);
        }
        if !self.settings_open
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma))
        {
            self.open_settings(ctx);
        }
        if !self.settings_open
            && ctx.input_mut(|input| {
                input.consume_key(
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                    egui::Key::L,
                )
            })
        {
            self.toggle_layout();
        }
        if self.settings_open {
            ctx.memory_mut(|memory| memory.set_modal_layer(chrome::settings_modal_layer()));
        }
        available_width
    }

    /// Scheme currently applied to the UI: the settings draft while the
    /// settings dialog is open (for live preview), otherwise the saved one.
    pub(super) fn active_scheme(&self) -> ColorScheme {
        let id = if self.settings_open {
            &self.settings_scheme
        } else {
            &self.settings.color_scheme
        };
        scheme_by_id(id)
    }

    /// Re-probe every registered backend using the current draft overrides.
    pub fn refresh_discovery(&mut self) {
        let entries = discovery_entries(&self.registry, &self.settings_overrides);
        self.discovery.refresh(&entries);
    }

    /// Drain completed discovery results and report whether a repaint is needed.
    pub(super) fn poll_discovery(&mut self) -> bool {
        self.discovery.poll()
    }

    /// Invalidate cached discovery for one draft override edit.
    pub fn invalidate_discovery(&mut self, id: BackendId) {
        self.discovery.invalidate(id);
    }

    /// Availability for a backend entry.
    ///
    /// The active backend uses live worker status while the draft override
    /// matches the saved override; other entries, or edited drafts, use the
    /// discovery cache for the draft key.
    pub fn availability_for(
        &self,
        id: BackendId,
        draft_override: Option<&str>,
    ) -> BackendAvailability {
        if self.registry.get(id).is_none() {
            return BackendAvailability::Unavailable {
                message: manifest_unavailable_message(id),
            };
        }
        let draft = normalize_override_exe(draft_override);
        if id == self.active_backend {
            if let Some(manifest) = self.registry.get(id) {
                let saved = if crate::cas::manifest_uses_override(manifest) {
                    self.settings
                        .effective_override(&manifest.backend.override_key)
                } else {
                    None
                };
                if draft == saved {
                    return availability_from_status(&self.status);
                }
            }
        }
        self.discovery.availability(id, draft.as_deref())
    }

    pub fn poll_bridge_events(&mut self) {
        let mut terminal_outcome = false;
        while let Ok(event) = self.bridge.events().try_recv() {
            match event {
                BackendEvent::Status(status) => {
                    match &status {
                        BackendStatus::Starting | BackendStatus::Restarting => {
                            self.browser.reset_constants_for_restart();
                        }
                        BackendStatus::Error(message) => {
                            self.browser.set_constants_bridge_error(message.clone());
                        }
                        BackendStatus::Ready { .. } => {}
                    }
                    if matches!(&status, BackendStatus::Restarting | BackendStatus::Error(_)) {
                        self.invalidate_result_cache();
                    }
                    self.status = status;
                }
                // Started carries no status payload; the entry stays Pending
                // until a Completed/Cancelled event arrives.
                BackendEvent::Started { .. } => {}
                BackendEvent::Completed { id, outcome } => {
                    if let Some(route) = self.inspect_routes.remove(&id) {
                        self.apply_inspect_outcome(route, outcome);
                        continue;
                    }
                    if let Some(route) = self.formula_calculation_routes.remove(&id) {
                        self.apply_formula_calculation_outcome(route, outcome);
                        continue;
                    }
                    if let Some(route) = self.plot_resample_routes.remove(&id) {
                        self.apply_plot_resample_outcome(route, outcome);
                        continue;
                    }
                    let target = self
                        .session
                        .entries
                        .iter()
                        .find(|entry| entry.id == id)
                        .map(|entry| (entry.kind.clone(), entry.backend));
                    if let Some((kind, backend)) = target {
                        let pending_key = self.pending_result_keys.remove(&id);
                        let background = self
                            .pending_plot_backgrounds
                            .remove(&id)
                            .unwrap_or_else(|| plot_style(&scheme::default_scheme()).background);
                        let error_label = self.registry.error_label(backend);
                        let mut cacheable_result = None;
                        let (plot_data, mapped) = match outcome {
                            Ok(mut result) => {
                                let plot_data = if result.ok
                                    && matches!(kind, crate::mathlang::CalculationKind::Plot)
                                {
                                    result.plot_data.take()
                                } else {
                                    None
                                };
                                if result.ok && pending_key.is_some() {
                                    cacheable_result = Some(result.clone());
                                }
                                let mapped = outcome_from_result_for_backend_with_error_label(
                                    &kind,
                                    Ok(result),
                                    background,
                                    error_label.as_str(),
                                );
                                (plot_data, mapped)
                            }
                            Err(message) => (
                                None,
                                outcome_from_result_for_backend_with_error_label(
                                    &kind,
                                    Err(message),
                                    background,
                                    error_label.as_str(),
                                ),
                            ),
                        };
                        let mapped_is_plot = matches!(mapped, Outcome::Plot { .. });
                        let mapped_is_error = matches!(mapped, Outcome::Error { .. });
                        self.session.complete(id, mapped);
                        if mapped_is_error {
                            self.invalidate_result_cache();
                        } else if let (Some(key), Some(result)) = (pending_key, cacheable_result) {
                            if key.backend == self.active_backend
                                && key.session_revision == self.session_revision
                            {
                                self.result_cache.insert(key, result);
                            }
                        }
                        if mapped_is_plot {
                            if let Some(data) = plot_data {
                                self.store_initial_plot_data(id, data);
                            }
                        }
                        terminal_outcome = true;
                    }
                }
                BackendEvent::Cancelled { id } => {
                    if let Some(route) = self.inspect_routes.remove(&id) {
                        self.apply_inspect_cancelled(route);
                        continue;
                    }
                    if let Some(route) = self.formula_calculation_routes.remove(&id) {
                        self.apply_formula_calculation_cancelled(route);
                        continue;
                    }
                    if let Some(route) = self.plot_resample_routes.remove(&id) {
                        self.apply_plot_resample_cancelled(route);
                        continue;
                    }
                    self.pending_plot_backgrounds.remove(&id);
                    self.invalidate_result_cache();
                    self.session.cancel(id);
                    terminal_outcome = true;
                }
                BackendEvent::ReplayWarning { message } => {
                    self.invalidate_result_cache();
                    self.replay_warning = Some(message);
                }
                BackendEvent::ConstantsLoaded { outcome } => {
                    self.browser.set_constants_outcome(outcome);
                }
            }
        }
        if terminal_outcome {
            let _ = save_history(&data_dir(), &self.session.history_for_save());
        }
        self.dispatch_due_plot_resamples();
    }

    pub fn active_manifest(&self) -> Option<&BackendManifest> {
        self.registry.get(self.active_backend)
    }

    pub fn active_display_name(&self) -> String {
        self.registry.display_name(self.active_backend)
    }

    pub fn active_code_label(&self) -> String {
        self.registry.code_label(self.active_backend)
    }

    pub fn active_raw_code_label(&self) -> String {
        self.registry.raw_code_label(self.active_backend)
    }

    pub fn active_raw_prefix(&self) -> String {
        self.active_manifest()
            .map(|manifest| manifest.syntax.raw_prefix.clone())
            .unwrap_or_else(|| "sage:".to_string())
    }

    pub fn active_capabilities(&self) -> BackendCapabilities {
        self.registry
            .capabilities(self.active_backend)
            .unwrap_or_else(|| BackendCapabilities::for_backend(self.active_backend))
    }

    pub fn active_backend_supports(&self, feature: BackendFeature) -> bool {
        self.active_capabilities().supports(feature)
    }

    pub(super) fn active_unsupported_message(&self, feature: BackendFeature) -> String {
        let display_name = self.active_display_name();
        self.active_capabilities()
            .unsupported_message_with_backend_name(feature, &display_name)
    }

    pub(super) fn lower_input_active(
        &self,
        input: &str,
    ) -> Result<LoweredCalculation, Vec<Diagnostic>> {
        let manifest = self.registry.get(self.active_backend);
        lower_input_for_backend(self.active_backend, manifest, input)
    }

    fn spawn_backend_handle(&self, backend: BackendId) -> BackendHandle {
        let overrides = self.settings.effective_overrides();
        (self.backend_factory)(backend, &overrides)
    }

    /// Invalidate cached evaluation results and any pending cache inserts.
    /// Bumping the session revision also discards results for requests that
    /// were submitted before a mutation or invalidation.
    pub(crate) fn invalidate_result_cache(&mut self) {
        self.result_cache.clear();
        self.pending_result_keys.clear();
        self.inspect.cache.clear();
        self.session_revision = self.session_revision.wrapping_add(1);
    }

    /// Replace the active backend worker and apply backend-switch semantics:
    /// shutdown the previous worker, mark pending entries cancelled while
    /// preserving completed history and selection, clear stale replay warnings
    /// and constants catalogs, and invalidate backend-dependent previews.
    pub(crate) fn switch_backend(&mut self, backend: BackendId, handle: BackendHandle) {
        let previous = std::mem::replace(&mut self.bridge, handle);
        previous.shutdown();
        self.invalidate_result_cache();
        self.active_backend = backend;
        self.status = BackendStatus::Starting;
        let cancelled = self.session.cancel_pending();
        self.pending_plot_backgrounds.clear();
        self.cancel_plot_resamples_on_backend_switch();
        self.replay_warning = None;
        let manifest = self.registry.get(backend).cloned();
        if let Some(manifest) = manifest {
            self.browser.set_active_manifest(&manifest);
        } else {
            self.browser.set_active_backend(backend);
        }
        self.cancel_formula_calculations_on_backend_switch();
        self.cancel_inspect_on_backend_switch();
        self.result_unit_picker = None;
        let previous_popup = self.assist_popup.take();
        self.compiled_input = None;
        self.diagnostics.clear();
        self.diagnostic_submitted = false;
        if !self.input.trim().is_empty() {
            self.refresh_diagnostics();
        }
        if previous_popup
            .as_ref()
            .is_some_and(|popup| popup.mode == crate::assist::PopupMode::Completion)
        {
            self.assist_popup = previous_popup;
            self.refresh_completion_popup();
        }
        if cancelled {
            let _ = save_history(&data_dir(), &self.session.history_for_save());
        }
    }

    pub(crate) fn usage_now_secs(&self) -> u64 {
        self.usage_clock.unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_secs())
                .unwrap_or(0)
        })
    }

    fn current_cursor_byte(&self) -> usize {
        let mut cursor = self
            .pending_cursor
            .unwrap_or(self.last_cursor_byte)
            .min(self.input.len());
        while cursor > 0 && !self.input.is_char_boundary(cursor) {
            cursor -= 1;
        }
        cursor
    }

    /// Record one accepted completion suggestion and persist usage atomically.
    pub(super) fn record_completion_use(&mut self, row: &AssistRow) {
        let now = self.usage_now_secs();
        self.usage.record_use(row.kind, &row.insert_text, now);
        let path = usage_path_in(&self.config_dir);
        if let Err(error) = self.usage.save(&path) {
            self.settings_error = Some(format!("Could not save completion usage: {error}"));
        }
    }

    /// Rebuild an open completion popup with current site/capabilities/usage.
    pub(super) fn refresh_completion_popup(&mut self) {
        if self
            .assist_popup
            .as_ref()
            .is_none_or(|popup| popup.mode != crate::assist::PopupMode::Completion)
        {
            return;
        }
        let cursor = self.current_cursor_byte();
        let vars = session_var_names(&self.session.entries);
        let capabilities = self.active_capabilities();
        let now = self.usage_now_secs();
        let updated = crate::assist::update_popup_ranked(
            self.assist_popup.as_ref(),
            &self.input,
            cursor,
            &self.browser.constants_catalog,
            &vars,
            false,
            &capabilities,
            &self.usage,
            now,
        );
        self.assist_popup = updated;
    }

    /// Clear completion usage counters, remove the persisted usage file, and
    /// refresh any open completion popup without touching unrelated UI state.
    pub(super) fn reset_completion_usage(&mut self) {
        self.usage.clear();
        let path = usage_path_in(&self.config_dir);
        let result = match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        };
        match result {
            Ok(()) => {
                self.settings_usage_status = Some("Completion usage reset.".to_string());
                self.settings_error = None;
            }
            Err(error) => {
                self.settings_usage_status = None;
                self.settings_error = Some(format!("Could not reset completion usage: {error}"));
            }
        }
        self.refresh_completion_popup();
    }

    pub(super) fn apply_browser_action(&mut self, action: BrowserAction) {
        if action.refresh_constants {
            self.bridge.refresh_constants();
        }
        if let Some(request) = action.formula_calculation {
            self.submit_formula_calculation(request);
        }
        if let Some(input) = action.load_input {
            self.apply_example(&input);
            self.browser.open = false;
        } else if action.close {
            self.browser.open = false;
        }
    }

    pub(super) fn dismiss_replay_warning(&mut self) {
        self.replay_warning = None;
    }

    fn open_settings(&mut self, ctx: &egui::Context) {
        ctx.memory_mut(|memory| memory.surrender_focus(input::input_id()));
        self.settings_focus_pending = true;
        self.settings_modal_was_open = true;
        self.settings_layout = self.settings.layout;
        self.settings_scheme = self.settings.color_scheme.clone();
        self.settings_backend = self.settings.backend;
        self.settings_overrides = self.settings.effective_overrides();
        self.settings_pandoc = self.settings.pandoc.clone().unwrap_or_default();
        self.settings_export_format = self.settings.export_format;
        self.settings_export_typst_template = self
            .settings
            .export_typst_template
            .clone()
            .unwrap_or_default();
        self.settings_export_latex_preamble = self
            .settings
            .export_latex_preamble
            .clone()
            .unwrap_or_default();
        self.settings_export_clean = self.settings.export_clean;
        self.settings_usage_status = None;
        self.settings_open = true;
        self.refresh_discovery();
    }

    fn close_settings(&mut self, ctx: &egui::Context) {
        self.settings_open = false;
        self.settings_focus_pending = false;
        self.settings_modal_was_open = false;
        self.settings_usage_status = None;
        self.settings_layout = self.settings.layout;
        self.settings_scheme = self.settings.color_scheme.clone();
        self.settings_backend = self.settings.backend;
        self.settings_overrides = self.settings.effective_overrides();
        self.settings_pandoc = self.settings.pandoc.clone().unwrap_or_default();
        self.settings_export_format = self.settings.export_format;
        self.settings_export_typst_template = self
            .settings
            .export_typst_template
            .clone()
            .unwrap_or_default();
        self.settings_export_latex_preamble = self
            .settings
            .export_latex_preamble
            .clone()
            .unwrap_or_default();
        self.settings_export_clean = self.settings.export_clean;
        self.focus_input = true;
        ctx.memory_mut(|memory| memory.request_focus(input::input_id()));
    }

    fn toggle_layout(&mut self) {
        self.settings.layout = match self.settings.layout {
            LayoutMode::Rail => LayoutMode::Desk,
            LayoutMode::Desk => LayoutMode::Rail,
        };
        self.persist_settings();
    }

    fn persist_settings(&mut self) {
        match save_settings(&self.config_dir, &self.settings) {
            Ok(()) => self.settings_error = None,
            Err(err) => {
                self.settings_error = Some(format!("Could not save settings: {err}"));
            }
        }
    }
}

impl eframe::App for LocalCasApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_bridge_events();
        for outcome in self.typst.poll(ui.ctx()) {
            if let typst::TypstOutcome::Copied { id, .. } = outcome {
                result_card::record_copy_confirmation(ui.ctx(), id, "Copied Typst.");
            }
        }
        self.export.poll();

        let ctx = ui.ctx().clone();
        if self.poll_discovery() {
            ctx.request_repaint();
        }
        let active_scheme = self.active_scheme();
        if active_scheme.id != self.last_scheme_id {
            self.last_scheme_id = active_scheme.id.to_string();
            self.render_generation = self.render_generation.wrapping_add(1);
            self.renderer.set_generation(self.render_generation);
        }
        self.renderer.poll(&ctx);
        apply_visuals(&ctx, &active_scheme);

        let available_width = self.handle_global_shortcuts(&ctx);

        self.sync_tour_layout();
        self.chrome_ui(ui, available_width);

        let browser_style = math_style(&active_scheme, ctx.pixels_per_point());
        let browser_action =
            browser::browser_window_ui(&ctx, &mut self.browser, &mut self.renderer, &browser_style);
        self.apply_browser_action(browser_action);

        self.inspect_window_ui(&ctx);
        self.settings_dialog_ui(&ctx);

        let overlay_result = tour::tour_overlay_ui(
            &ctx,
            &mut self.tour,
            self.settings.layout,
            &self.tour_targets,
            &mut self.tour_callout_size,
        );
        self.apply_tour_overlay_result(&ctx, overlay_result);

        let plot_scheme = self.active_scheme();
        let plot_now_ms = self.plot_now_ms();
        plot_window::show_plot_windows(&ctx, &mut self.plot_windows, &plot_scheme, plot_now_ms);
        self.cleanup_closed_plot_windows();
        self.schedule_plot_repaint(&ctx);
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "eval_cache_tests.rs"]
mod eval_cache_tests;
