//! Guided tour / first-run onboarding: pure state machine, layout-aware
//! steps/targets, geometry helpers, and the egui overlay renderer.

use std::collections::HashMap;
use std::path::Path;

use super::state::{save_settings, LayoutMode, Settings};

pub type TourTargets = HashMap<TourTarget, egui::Rect>;

/// Demo expression loaded by the tour's **Try it** action (never auto-run).
pub const TOUR_DEMO_INPUT: &str = "int 1/(1+x^2) dx";

pub const CALLOUT_WIDTH: f32 = 360.0;
pub const CALLOUT_HEIGHT: f32 = 190.0;
pub const CALLOUT_MARGIN: f32 = 12.0;
pub const CALLOUT_GAP: f32 = 8.0;
pub const NARROW_TOUR_WIDTH: f32 = 480.0;

pub fn default_callout_size() -> egui::Vec2 {
    egui::vec2(CALLOUT_WIDTH, CALLOUT_HEIGHT)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TourTarget {
    Header,
    ExamplesButton,
    SettingsButton,
    Preview,
    InputCard,
    RailHistory,
    DeskHistory,
    DeskResult,
    DeskTemplates,
    HelpPanel,
}

impl TourTarget {
    pub const ALL: [TourTarget; 10] = [
        TourTarget::Header,
        TourTarget::ExamplesButton,
        TourTarget::SettingsButton,
        TourTarget::Preview,
        TourTarget::InputCard,
        TourTarget::RailHistory,
        TourTarget::DeskHistory,
        TourTarget::DeskResult,
        TourTarget::DeskTemplates,
        TourTarget::HelpPanel,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TourStep {
    pub id: &'static str,
    pub target: TourTarget,
    pub title: &'static str,
    pub body: &'static str,
    pub demo_input: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TourState {
    pub active: bool,
    pub step: usize,
}

impl TourState {
    pub fn start(&mut self) {
        self.active = true;
        self.step = 0;
    }

    /// Advance one step. On the last step this finishes the tour and returns
    /// `true` so the caller persists completion.
    pub fn next(&mut self, total: usize) -> bool {
        if !self.active {
            return false;
        }
        if total == 0 || self.step + 1 >= total {
            self.active = false;
            self.step = 0;
            return true;
        }
        self.step += 1;
        false
    }

    pub fn back(&mut self) {
        if self.active {
            self.step = self.step.saturating_sub(1);
        }
    }

    /// Dismiss the tour, reporting whether completion should be persisted.
    pub fn skip(&mut self) -> bool {
        let was_active = self.active;
        self.active = false;
        self.step = 0;
        was_active
    }

    /// Finish the tour, reporting whether completion should be persisted.
    pub fn finish(&mut self) -> bool {
        self.skip()
    }

    pub fn current(&self) -> Option<usize> {
        self.active.then_some(self.step)
    }

    pub fn progress_label(&self, total: usize) -> String {
        if total == 0 {
            return "0 / 0".to_string();
        }
        let current = self.step.min(total - 1) + 1;
        format!("{current} / {total}")
    }

    /// Clamp the current step after a layout change (or an empty step list).
    pub fn clamp(&mut self, total: usize) {
        if total == 0 {
            self.active = false;
            self.step = 0;
        } else if self.active {
            self.step = self.step.min(total - 1);
        } else {
            self.step = 0;
        }
    }
}

static RAIL_STEPS: [TourStep; 8] = [
    TourStep {
        id: "rail-welcome",
        target: TourTarget::Header,
        title: "Welcome to localcas",
        body: "This header shows the localcas logo, the Sage status pill, and quick buttons for Help, Examples, and Settings. The status pill reports the Sage connection or points you to Settings if the interpreter is missing.",
        demo_input: None,
    },
    TourStep {
        id: "rail-input-preview",
        target: TourTarget::Preview,
        title: "Type friendly math, see it typeset",
        body: "Type calculator-style math in the input card below; the live typeset preview updates as you type. Try it loads a demo into the editor without running it — press Enter when you are ready.",
        demo_input: Some(TOUR_DEMO_INPUT),
    },
    TourStep {
        id: "rail-enter-tab",
        target: TourTarget::InputCard,
        title: "Enter evaluates, Tab completes",
        body: "Press Enter to evaluate, queuing behind any running calculation. Completion is Tab-only: press Tab to open the completion popup, Shift+Tab to move backward, and Enter always evaluates instead of accepting a completion.",
        demo_input: None,
    },
    TourStep {
        id: "rail-results-history",
        target: TourTarget::RailHistory,
        title: "Results, history, and copy actions",
        body: "Each calculation appears in the history with its typeset result. Result cards offer Copy LaTeX, Copy Typst, Copy Sage, and Copy text actions; Cancel stops a running calculation.",
        demo_input: None,
    },
    TourStep {
        id: "rail-help-templates",
        target: TourTarget::HelpPanel,
        title: "Contextual help, examples, and templates",
        body: "The help rail follows the construct under your cursor with contextual help, clickable examples that load without running, and templates that insert snippets with the cursor in the first blank. Browse examples and Formula collection open the browser.",
        demo_input: None,
    },
    TourStep {
        id: "rail-session-vars",
        target: TourTarget::RailHistory,
        title: "Session variables and symbolic constants",
        body: "Assign a value with a = 5 and reuse it in later calculations, or declare a symbolic constant with phi = const. Session variables and constants are available in Tab completion and history.",
        demo_input: None,
    },
    TourStep {
        id: "rail-settings-browser",
        target: TourTarget::SettingsButton,
        title: "Settings and the Examples browser",
        body: "Settings switches between the REPL + help rail and Calculator desk layouts, changes the color scheme, and sets Sage Python or Pandoc overrides. The header Examples button opens the Examples and formula browser.",
        demo_input: None,
    },
    TourStep {
        id: "rail-plots-raw-sage",
        target: TourTarget::RailHistory,
        title: "Plots and raw Sage",
        body: "Plot commands such as plot(sin(x)) render scheme-styled plots in history. For anything beyond friendly notation, start a line with sage: to send raw Sage to the shared session.",
        demo_input: None,
    },
];

static DESK_STEPS: [TourStep; 8] = [
    TourStep {
        id: "desk-welcome",
        target: TourTarget::Header,
        title: "Welcome to localcas",
        body: "This header shows the localcas logo, the Sage status pill, and quick buttons for Help, Examples, and Settings. The status pill reports the Sage connection or points you to Settings if the interpreter is missing.",
        demo_input: None,
    },
    TourStep {
        id: "desk-input-preview",
        target: TourTarget::Preview,
        title: "Type friendly math, see it typeset",
        body: "Type calculator-style math in the input card; the large live typeset preview above it updates as you type. Try it loads a demo into the editor without running it — press Enter to evaluate.",
        demo_input: Some(TOUR_DEMO_INPUT),
    },
    TourStep {
        id: "desk-enter-tab",
        target: TourTarget::InputCard,
        title: "Enter evaluates, Tab completes",
        body: "Press Enter to evaluate, queuing behind any running calculation. Completion is Tab-only: press Tab to open the completion popup, Shift+Tab to move backward, and Enter always evaluates instead of accepting a completion.",
        demo_input: None,
    },
    TourStep {
        id: "desk-results-history",
        target: TourTarget::DeskResult,
        title: "Results, history, and copy actions",
        body: "The selected result appears in the result card with Copy LaTeX, Copy Typst, Copy Sage, and Copy text actions. Pick any entry in the left History sidebar; Cancel stops a running calculation.",
        demo_input: None,
    },
    TourStep {
        id: "desk-help-templates",
        target: TourTarget::DeskTemplates,
        title: "Templates, contextual help, and examples",
        body: "Template chips insert common constructs with the cursor in the first blank. The right-hand help drawer (F1) provides contextual help, clickable examples, and collections that open the Examples and formula browser.",
        demo_input: None,
    },
    TourStep {
        id: "desk-session-vars",
        target: TourTarget::DeskHistory,
        title: "Session variables and symbolic constants",
        body: "Assign a value with a = 5 and reuse it later, or declare a symbolic constant with phi = const. Successful assignments and constants appear in the History sidebar and in Tab completion.",
        demo_input: None,
    },
    TourStep {
        id: "desk-settings-browser",
        target: TourTarget::SettingsButton,
        title: "Settings and the Examples browser",
        body: "Settings switches between the Calculator desk and REPL + help rail layouts, changes the color scheme, and sets Sage Python or Pandoc overrides. The header Examples button opens the Examples and formula browser.",
        demo_input: None,
    },
    TourStep {
        id: "desk-plots-raw-sage",
        target: TourTarget::DeskResult,
        title: "Plots and raw Sage",
        body: "Plot commands such as plot(sin(x)) render scheme-styled plots in the result card. For anything beyond friendly notation, start a line with sage: to send raw Sage to the shared session.",
        demo_input: None,
    },
];

pub fn steps_for_layout(layout: LayoutMode) -> &'static [TourStep] {
    match layout {
        LayoutMode::Rail => &RAIL_STEPS,
        LayoutMode::Desk => &DESK_STEPS,
    }
}

fn clamp_axis(value: f32, min: f32, max: f32) -> f32 {
    if max <= min {
        min
    } else {
        value.clamp(min, max)
    }
}

fn visible_target(target: Option<egui::Rect>, viewport: egui::Rect) -> Option<egui::Rect> {
    let target = target?;
    if target.width() <= 0.0 || target.height() <= 0.0 {
        return None;
    }
    let visible = target.intersect(viewport);
    (visible.width() > 0.5 && visible.height() > 0.5).then_some(target)
}

fn centered_callout(card_size: egui::Vec2, viewport: egui::Rect) -> egui::Rect {
    let margin_x = CALLOUT_MARGIN.min((viewport.width() * 0.5).max(0.0));
    let margin_y = CALLOUT_MARGIN.min((viewport.height() * 0.5).max(0.0));
    let avail_w = (viewport.width() - 2.0 * margin_x).max(0.0);
    let avail_h = (viewport.height() - 2.0 * margin_y).max(0.0);
    let w = card_size.x.max(0.0).min(avail_w);
    let h = card_size.y.max(0.0).min(avail_h);
    let x = viewport.left() + margin_x + (avail_w - w) * 0.5;
    let y = viewport.top() + margin_y + (avail_h - h) * 0.5;
    egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h))
}

/// Place the callout card near `target` inside `viewport`.
///
/// Prefers below the target, then above; clamps horizontally and vertically
/// inside the viewport. Falls back to a centered card when the target is
/// absent/off-screen or the viewport is narrow.
pub fn callout_rect(
    target: Option<egui::Rect>,
    card_size: egui::Vec2,
    viewport: egui::Rect,
) -> egui::Rect {
    let Some(target) = visible_target(target, viewport) else {
        return centered_callout(card_size, viewport);
    };
    if viewport.width() < NARROW_TOUR_WIDTH {
        return centered_callout(card_size, viewport);
    }

    let margin_x = CALLOUT_MARGIN.min((viewport.width() * 0.5).max(0.0));
    let margin_y = CALLOUT_MARGIN.min((viewport.height() * 0.5).max(0.0));
    let avail_w = (viewport.width() - 2.0 * margin_x).max(0.0);
    let avail_h = (viewport.height() - 2.0 * margin_y).max(0.0);
    let w = card_size.x.max(0.0).min(avail_w);
    let h = card_size.y.max(0.0).min(avail_h);

    let min_x = viewport.left() + margin_x;
    let max_x = (viewport.right() - margin_x - w).max(min_x);
    let x = clamp_axis(target.center().x - w * 0.5, min_x, max_x);

    let min_y = viewport.top() + margin_y;
    let max_y = (viewport.bottom() - margin_y - h).max(min_y);
    let below_y = target.bottom() + CALLOUT_GAP;
    let above_y = target.top() - CALLOUT_GAP - h;
    let y = if below_y <= max_y {
        below_y.max(min_y)
    } else if above_y >= min_y {
        above_y.min(max_y)
    } else {
        let space_below = (viewport.bottom() - margin_y) - (target.bottom() + CALLOUT_GAP);
        let space_above = (target.top() - CALLOUT_GAP) - (viewport.top() + margin_y);
        if space_below >= space_above {
            clamp_axis(below_y, min_y, max_y)
        } else {
            clamp_axis(above_y, min_y, max_y)
        }
    };

    egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h))
}

/// The visible highlight rectangle for a target, or `None` when absent or
/// completely off-screen.
pub fn highlight_rect(target: Option<egui::Rect>, viewport: egui::Rect) -> Option<egui::Rect> {
    let target = visible_target(target, viewport)?;
    Some(target.intersect(viewport))
}

/// Scheme-aware dimmed backdrop color derived from egui `Visuals`.
pub fn backdrop_color(visuals: &egui::Visuals) -> egui::Color32 {
    let base = if visuals.dark_mode {
        visuals.extreme_bg_color
    } else {
        visuals.text_color()
    };
    egui::Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 140)
}

pub fn highlight_color(visuals: &egui::Visuals) -> egui::Color32 {
    visuals.selection.bg_fill
}

pub fn should_auto_start(settings: &Settings) -> bool {
    !settings.tour_completed
}

/// Mark the tour complete and persist settings best-effort.
pub fn persist_tour_completed(settings: &mut Settings, dir: &Path) -> std::io::Result<()> {
    settings.tour_completed = true;
    save_settings(dir, settings)
}

/// Consume Escape while the tour is active, skipping it and returning true so
/// the caller persists completion.
pub fn consume_escape(ctx: &egui::Context, tour: &mut TourState) -> bool {
    if !tour.active {
        return false;
    }
    let pressed =
        ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    if pressed {
        tour.skip();
        true
    } else {
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TourOverlayResult {
    pub completed: bool,
    pub try_demo: bool,
    pub acted: bool,
}

impl TourOverlayResult {
    /// True when the overlay mutated tour or editor state this frame and the
    /// app must restore editor focus and request a repaint.
    pub fn changed_state(self) -> bool {
        self.acted || self.completed || self.try_demo
    }
}

/// Paint the non-interactable backdrop/highlight and the interactive callout.
///
/// The backdrop is a hover-only foreground area so pointer clicks pass
/// through to underlying widgets (including a running calculation's Cancel
/// button). Only the callout area accepts clicks on its own controls.
pub fn tour_overlay_ui(
    ctx: &egui::Context,
    tour: &mut TourState,
    layout: LayoutMode,
    targets: &TourTargets,
    callout_size: &mut egui::Vec2,
) -> TourOverlayResult {
    let steps = steps_for_layout(layout);
    if !tour.active || steps.is_empty() {
        tour.clamp(steps.len());
        return TourOverlayResult::default();
    }
    tour.clamp(steps.len());
    let Some(step_index) = tour.current() else {
        return TourOverlayResult::default();
    };
    let Some(step) = steps.get(step_index) else {
        tour.clamp(steps.len());
        return TourOverlayResult::default();
    };

    let viewport = ctx.content_rect();
    let visuals = ctx.global_style().visuals.clone();
    let target = targets.get(&step.target).copied();
    let callout = callout_rect(target, *callout_size, viewport);
    let highlight = highlight_rect(target, viewport);
    let dim = backdrop_color(&visuals);
    let accent = highlight_color(&visuals);

    let _backdrop = egui::Area::new(egui::Id::unique("localcas-tour-backdrop"))
        .order(egui::Order::Foreground)
        .interactable(false)
        .fixed_pos(viewport.min)
        .show(ctx, |ui| {
            ui.set_min_size(viewport.size());
            let painter = ui.painter();
            if let Some(highlight) = highlight {
                let highlighted = highlight.expand(2.0).intersect(viewport);
                let top = egui::Rect::from_min_max(
                    viewport.min,
                    egui::pos2(viewport.max.x, highlighted.min.y),
                );
                let bottom = egui::Rect::from_min_max(
                    egui::pos2(viewport.min.x, highlighted.max.y),
                    viewport.max,
                );
                let left = egui::Rect::from_min_max(
                    egui::pos2(viewport.min.x, highlighted.min.y),
                    egui::pos2(highlighted.min.x, highlighted.max.y),
                );
                let right = egui::Rect::from_min_max(
                    egui::pos2(highlighted.max.x, highlighted.min.y),
                    viewport.max,
                );
                for band in [top, bottom, left, right] {
                    if band.width() > 0.0 && band.height() > 0.0 {
                        painter.rect_filled(band, 0, dim);
                    }
                }
                painter.rect_stroke(
                    highlighted,
                    egui::CornerRadius::same(6),
                    egui::Stroke::new(2.5, accent),
                    egui::StrokeKind::Inside,
                );
            } else {
                painter.rect_filled(viewport, 0, dim);
            }
        });

    let progress = tour.progress_label(steps.len());
    let card_width = callout.width().max(1.0);
    let last_step = step_index + 1 >= steps.len();
    let mut back = false;
    let mut next = false;
    let mut skip = false;
    let mut finish = false;
    let mut try_it = false;

    let callout_response = egui::Area::new(egui::Id::unique("localcas-tour-callout"))
        .order(egui::Order::Foreground)
        .fixed_pos(callout.min)
        .movable(false)
        .show(ctx, |ui| {
            ui.set_min_width(card_width);
            ui.set_max_width(card_width);
            egui::Frame::new()
                .fill(visuals.window_fill)
                .stroke(egui::Stroke::new(1.5, accent))
                .corner_radius(8)
                .inner_margin(egui::Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.set_width((card_width - 28.0).max(1.0));
                    ui.horizontal(|ui| {
                        ui.weak("Guided tour");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.strong(progress.as_str());
                        });
                    });
                    ui.add_space(2.0);
                    ui.label(egui::RichText::new(step.title).strong().size(16.0));
                    ui.add_space(2.0);
                    ui.add(egui::Label::new(step.body).wrap());

                    if let Some(demo) = step.demo_input {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .button("Try it")
                                .on_hover_text(
                                    "Load the demo into the editor and focus it without running it",
                                )
                                .clicked()
                            {
                                try_it = true;
                            }
                            ui.label(egui::RichText::new(demo).monospace().weak());
                        });
                    }

                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(step_index > 0, egui::Button::new("Back"))
                            .clicked()
                        {
                            back = true;
                        }
                        if last_step {
                            if ui.button("Finish").clicked() {
                                finish = true;
                            }
                        } else if ui.button("Next").clicked() {
                            next = true;
                        }
                        if ui.button("Skip").clicked() {
                            skip = true;
                        }
                    });
                });
        });

    let measured = callout_response.response.rect.size();
    if measured.x > 0.0 && measured.y > 0.0 {
        *callout_size = measured;
    }

    let mut result = TourOverlayResult {
        completed: false,
        try_demo: try_it,
        acted: try_it,
    };
    if back {
        tour.back();
        result.acted = true;
    }
    if skip {
        result.completed |= tour.skip();
        result.acted = true;
    }
    if finish {
        result.completed |= tour.finish();
        result.acted = true;
    }
    if next {
        result.completed |= tour.next(steps.len());
        result.acted = true;
    }
    if result.changed_state() {
        // Event-driven eframe won't paint the updated callout/editor state
        // until the next input event unless we request a repaint.
        ctx.request_repaint();
    }
    result
}

#[cfg(test)]
mod tests {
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
                "localcas-tour-test-{}-{}-{}",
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

    fn viewport_800() -> egui::Rect {
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))
    }

    #[test]
    fn state_transitions_bounds_progress_and_finish_on_last() {
        let mut tour = TourState::default();
        assert!(!tour.active);
        assert_eq!(tour.step, 0);
        assert_eq!(tour.current(), None);
        assert!(
            !tour.skip(),
            "inactive skip needs no completion persistence"
        );
        assert!(!tour.finish(), "inactive finish needs no persistence");

        tour.start();
        assert!(tour.active);
        assert_eq!(tour.step, 0);
        assert_eq!(tour.current(), Some(0));
        assert_eq!(tour.progress_label(7), "1 / 7");

        // Back is bounded at the first step.
        tour.back();
        assert_eq!(tour.step, 0);

        assert!(!tour.next(7));
        assert_eq!(tour.step, 1);
        assert_eq!(tour.current(), Some(1));
        assert_eq!(tour.progress_label(7), "2 / 7");

        tour.back();
        assert_eq!(tour.step, 0);

        // Walking forward reaches the last step, and Next there finishes.
        for expected in 1..7 {
            assert!(!tour.next(7));
            assert_eq!(tour.step, expected);
        }
        assert_eq!(tour.progress_label(7), "7 / 7");
        assert!(tour.next(7), "Next on the last step reports completion");
        assert!(!tour.active);
        assert_eq!(tour.step, 0);
        assert_eq!(tour.current(), None);

        // Skip and Finish also deactivate and report completion.
        tour.start();
        tour.next(3);
        assert!(tour.skip());
        assert!(!tour.active);
        assert_eq!(tour.step, 0);

        tour.start();
        tour.next(3);
        assert!(tour.finish());
        assert!(!tour.active);
        assert_eq!(tour.step, 0);

        // start resets to step 0 even from a stale step.
        tour.step = 5;
        tour.start();
        assert!(tour.active);
        assert_eq!(tour.step, 0);

        // Clamping adapts to a shorter/empty step list safely.
        tour.step = 6;
        tour.clamp(4);
        assert_eq!(tour.step, 3);
        assert!(tour.active);
        tour.clamp(0);
        assert!(!tour.active);
        assert_eq!(tour.step, 0);
    }

    #[test]
    fn layout_steps_cover_required_topics_and_have_unique_ids() {
        assert_eq!(TOUR_DEMO_INPUT, "int 1/(1+x^2) dx");
        assert!(
            crate::mathlang::compile(TOUR_DEMO_INPUT).is_ok(),
            "Try it demo input must compile"
        );

        let rail = steps_for_layout(LayoutMode::Rail);
        let desk = steps_for_layout(LayoutMode::Desk);
        for (layout, steps) in [(LayoutMode::Rail, rail), (LayoutMode::Desk, desk)] {
            assert!(
                (7..=8).contains(&steps.len()),
                "{layout:?} must have 7-8 steps, got {}",
                steps.len()
            );
            let mut ids = std::collections::HashSet::new();
            for step in steps {
                assert!(ids.insert(step.id), "duplicate step id {}", step.id);
                assert!(!step.id.is_empty());
                assert!(!step.title.is_empty(), "empty title in {}", step.id);
                assert!(!step.body.is_empty(), "empty body in {}", step.id);
                assert!(
                    TourTarget::ALL.contains(&step.target),
                    "unknown target in {}",
                    step.id
                );
            }
            let demo_steps: Vec<&TourStep> = steps
                .iter()
                .filter(|step| step.demo_input.is_some())
                .collect();
            assert_eq!(
                demo_steps.len(),
                1,
                "{layout:?} needs exactly one Try it step"
            );
            assert_eq!(demo_steps[0].demo_input, Some(TOUR_DEMO_INPUT));

            let text = steps
                .iter()
                .map(|step| format!("{} {}", step.title, step.body))
                .collect::<Vec<_>>()
                .join(" ")
                .to_ascii_lowercase();
            for needle in [
                "header",
                "logo",
                "status",
                "input card",
                "live typeset preview",
                "enter",
                "tab",
                "tab-only",
                "completion popup",
                "history",
                "result",
                "copy latex",
                "copy typst",
                "copy sage",
                "contextual help",
                "clickable examples",
                "templates",
                "a = 5",
                "phi = const",
                "settings",
                "layout",
                "color scheme",
                "sage",
                "pandoc",
                "examples",
                "formula browser",
                "plots",
                "raw sage",
                "sage:",
            ] {
                assert!(
                    text.contains(needle),
                    "{layout:?} tour steps must mention `{needle}`"
                );
            }
        }

        let rail_targets: Vec<TourTarget> = rail.iter().map(|step| step.target).collect();
        let desk_targets: Vec<TourTarget> = desk.iter().map(|step| step.target).collect();
        for target in [
            TourTarget::Header,
            TourTarget::Preview,
            TourTarget::InputCard,
            TourTarget::SettingsButton,
        ] {
            assert!(rail_targets.contains(&target), "Rail missing {target:?}");
            assert!(desk_targets.contains(&target), "Desk missing {target:?}");
        }
        assert!(rail_targets.contains(&TourTarget::RailHistory));
        assert!(rail_targets.contains(&TourTarget::HelpPanel));
        assert!(desk_targets.contains(&TourTarget::DeskHistory));
        assert!(desk_targets.contains(&TourTarget::DeskResult));
        assert!(desk_targets.contains(&TourTarget::DeskTemplates));
    }

    #[test]
    fn tour_step_text_has_no_question_mark_help_instructions() {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            for step in steps_for_layout(layout) {
                assert!(
                    !step.title.contains('?') && !step.body.contains('?'),
                    "{layout:?} tour step {} still references a `?` control",
                    step.id
                );
            }
        }
    }

    #[test]
    fn callout_geometry_prefers_below_above_clamps_and_centers_fallback() {
        let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 800.0));
        let card = egui::vec2(360.0, 200.0);

        // Centered when there is no target.
        let centered = callout_rect(None, card, viewport);
        assert_eq!(centered.size(), card);
        assert!((centered.center().x - viewport.center().x).abs() < 0.01);
        assert!((centered.center().y - viewport.center().y).abs() < 0.01);

        // Off-screen target behaves like no target (centered).
        let offscreen =
            egui::Rect::from_min_size(egui::pos2(2000.0, 2000.0), egui::vec2(80.0, 40.0));
        assert_eq!(callout_rect(Some(offscreen), card, viewport), centered);

        // Prefers below a visible target, horizontally centered on it.
        let target = egui::Rect::from_min_max(egui::pos2(100.0, 100.0), egui::pos2(300.0, 150.0));
        let below = callout_rect(Some(target), card, viewport);
        assert_eq!(below.min.y, 150.0 + CALLOUT_GAP);
        assert!((below.center().x - target.center().x).abs() < 0.01);

        // Near the bottom it flips above; near the right it clamps inside.
        let low_target =
            egui::Rect::from_min_max(egui::pos2(100.0, 650.0), egui::pos2(300.0, 700.0));
        let above = callout_rect(Some(low_target), card, viewport);
        assert_eq!(above.max.y, 650.0 - CALLOUT_GAP);
        assert!(viewport.contains_rect(above));

        let right_target =
            egui::Rect::from_min_max(egui::pos2(800.0, 100.0), egui::pos2(980.0, 150.0));
        let clamped = callout_rect(Some(right_target), card, viewport);
        assert_eq!(clamped.max.x, viewport.max.x - CALLOUT_MARGIN);
        assert!(viewport.contains_rect(clamped));

        // Clamping keeps every placement inside the viewport.
        for (x, y, w, h) in [
            (0.0, 0.0, 50.0, 20.0),
            (900.0, 0.0, 100.0, 20.0),
            (900.0, 760.0, 100.0, 40.0),
            (450.0, 390.0, 100.0, 40.0),
        ] {
            let target = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
            let rect = callout_rect(Some(target), card, viewport);
            assert!(viewport.contains_rect(rect), "{rect:?} outside viewport");
        }

        // Narrow viewports center the callout and clamp its width.
        let narrow = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 600.0));
        let narrow_rect = callout_rect(Some(target), card, narrow);
        assert!(
            (narrow_rect.center().x - narrow.center().x).abs() < 0.01,
            "narrow viewport should center callout: {narrow_rect:?}"
        );
        assert!(narrow_rect.width() <= 400.0 - 2.0 * CALLOUT_MARGIN + 0.01);

        // Tiny viewport never panics and stays contained.
        let tiny = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(20.0, 20.0));
        let tiny_rect = callout_rect(Some(target), card, tiny);
        assert!(tiny.contains_rect(tiny_rect));
        let degenerate = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(0.0, 0.0));
        let _ = callout_rect(Some(target), card, degenerate);

        // Highlight only visible targets, clipped to the viewport.
        assert_eq!(highlight_rect(None, viewport), None);
        assert_eq!(highlight_rect(Some(offscreen), viewport), None);
        assert_eq!(highlight_rect(Some(target), viewport), Some(target));
        let partial = egui::Rect::from_min_max(egui::pos2(-50.0, 10.0), egui::pos2(50.0, 40.0));
        let clipped = highlight_rect(Some(partial), viewport).expect("visible sliver");
        assert_eq!(
            clipped,
            egui::Rect::from_min_max(egui::pos2(0.0, 10.0), egui::pos2(50.0, 40.0))
        );
    }

    #[test]
    fn colors_derive_from_visuals_for_light_and_dark_schemes() {
        let dark = crate::app::scheme::scheme_by_id("dark_laboratory");
        let light = crate::app::scheme::scheme_by_id("white_paper");

        let dark_ctx = egui::Context::default();
        crate::app::scheme::apply_visuals(&dark_ctx, &dark);
        let dark_visuals = dark_ctx.global_style().visuals.clone();

        let light_ctx = egui::Context::default();
        crate::app::scheme::apply_visuals(&light_ctx, &light);
        let light_visuals = light_ctx.global_style().visuals.clone();

        let dark_backdrop = backdrop_color(&dark_visuals);
        let light_backdrop = backdrop_color(&light_visuals);
        assert!(dark_backdrop.a() > 0 && dark_backdrop.a() < 255);
        assert!(light_backdrop.a() > 0 && light_backdrop.a() < 255);
        assert_ne!(dark_backdrop, light_backdrop);
        assert_eq!(
            highlight_color(&dark_visuals),
            dark_visuals.selection.bg_fill
        );
        assert_eq!(
            highlight_color(&light_visuals),
            light_visuals.selection.bg_fill
        );
    }

    #[test]
    fn first_run_eligibility_and_persistence_helpers() {
        let defaults = Settings::default();
        assert!(!defaults.tour_completed);
        assert!(should_auto_start(&defaults));

        let completed = Settings {
            tour_completed: true,
            ..Settings::default()
        };
        assert!(!should_auto_start(&completed));

        let dir = TestDir::new("persist");
        let config = dir.path().join("config");
        let mut settings = Settings {
            layout: LayoutMode::Desk,
            color_scheme: "nord".to_string(),
            sage_python: Some("/usr/bin/python".to_string()),
            pandoc: Some("/usr/bin/pandoc".to_string()),
            tour_completed: false,
        };
        persist_tour_completed(&mut settings, &config).unwrap();
        assert!(settings.tour_completed);
        let loaded = crate::app::load_settings(&config);
        assert!(loaded.tour_completed);
        assert_eq!(loaded.layout, LayoutMode::Desk);
        assert_eq!(loaded.color_scheme, "nord");
        assert_eq!(loaded.sage_python.as_deref(), Some("/usr/bin/python"));
        assert_eq!(loaded.pandoc.as_deref(), Some("/usr/bin/pandoc"));
        assert!(!should_auto_start(&loaded));

        // Save failure still reports completion in memory and returns the error.
        let blocked = dir.path().join("not-a-dir");
        fs::write(&blocked, "file").unwrap();
        let mut failing = Settings::default();
        assert!(persist_tour_completed(&mut failing, &blocked).is_err());
        assert!(failing.tour_completed);
    }

    #[test]
    fn escape_is_consumed_only_while_tour_is_active() {
        let raw = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };

        let ctx = egui::Context::default();
        let mut active = TourState::default();
        active.start();
        let output = ctx.run_ui(raw(), |ui| {
            assert!(consume_escape(ui.ctx(), &mut active));
            assert!(!active.active);
            assert!(
                !ui.input(|input| input.key_pressed(egui::Key::Escape)),
                "Esc must be consumed by the tour first"
            );
        });
        output.drop_without_applying_deltas();

        let ctx = egui::Context::default();
        let mut inactive = TourState::default();
        let output = ctx.run_ui(raw(), |ui| {
            assert!(!consume_escape(ui.ctx(), &mut inactive));
            assert!(
                ui.input(|input| input.key_pressed(egui::Key::Escape)),
                "Esc remains available for completion popup/input clear"
            );
        });
        output.drop_without_applying_deltas();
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

    fn raw_frame(events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(viewport_800()),
            events,
            ..Default::default()
        }
    }

    fn render_overlay_once(
        ctx: &egui::Context,
        tour: &mut TourState,
        layout: LayoutMode,
        targets: &TourTargets,
        size: &mut egui::Vec2,
    ) -> (TourOverlayResult, Vec<(String, egui::Rect)>) {
        // First frame is egui's invisible area sizing pass; the second frame
        // paints the visible callout.
        let warmup = ctx.run_ui(raw_frame(vec![]), |ui| {
            let _ = tour_overlay_ui(ui.ctx(), tour, layout, targets, size);
        });
        warmup.drop_without_applying_deltas();
        let mut result = TourOverlayResult::default();
        let output = ctx.run_ui(raw_frame(vec![]), |ui| {
            result = tour_overlay_ui(ui.ctx(), tour, layout, targets, size);
        });
        let texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        (result, texts)
    }

    #[test]
    fn overlay_renders_callout_progress_demo_and_controls() {
        let ctx = egui::Context::default();
        let dark = crate::app::scheme::scheme_by_id("dark_laboratory");
        crate::app::scheme::apply_visuals(&ctx, &dark);
        let mut tour = TourState::default();
        tour.start();
        let mut size = default_callout_size();
        let targets = TourTargets::new();

        // Centered fallback without targets still renders the callout.
        let (result, texts) =
            render_overlay_once(&ctx, &mut tour, LayoutMode::Rail, &targets, &mut size);
        assert!(!result.completed);
        assert!(!result.try_demo);
        let labels: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(labels.contains(&"Welcome to localcas"), "{labels:?}");
        assert!(
            labels.iter().any(|text| text.contains("1 / 8")),
            "{labels:?}"
        );
        assert!(labels.contains(&"Next"), "{labels:?}");
        assert!(labels.contains(&"Skip"), "{labels:?}");
        assert!(labels.contains(&"Back"), "{labels:?}");
        assert!(!labels.contains(&"Try it"));

        // Second step (demo step) shows Try it and progress 2 / 8.
        tour.next(8);
        let (_, texts) =
            render_overlay_once(&ctx, &mut tour, LayoutMode::Rail, &targets, &mut size);
        let labels: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(labels.contains(&"Try it"), "{labels:?}");
        assert!(
            labels.iter().any(|text| text.contains("2 / 8")),
            "{labels:?}"
        );

        // Last step swaps Next for Finish.
        tour.step = 7;
        let (_, texts) =
            render_overlay_once(&ctx, &mut tour, LayoutMode::Desk, &targets, &mut size);
        let labels: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(labels.contains(&"Finish"), "{labels:?}");
        assert!(
            labels.iter().any(|text| text.contains("8 / 8")),
            "{labels:?}"
        );
        assert!(!labels.contains(&"Next"), "{labels:?}");
    }

    fn click_overlay_label(
        ctx: &egui::Context,
        tour: &mut TourState,
        layout: LayoutMode,
        targets: &TourTargets,
        size: &mut egui::Vec2,
        label: &str,
    ) -> TourOverlayResult {
        let (_, texts) = render_overlay_once(ctx, tour, layout, targets, size);
        let pos = texts
            .iter()
            .find(|(text, _)| text == label)
            .map(|(_, rect)| rect.center())
            .unwrap_or_else(|| panic!("{label} button"));
        let mut combined = TourOverlayResult::default();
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
            let output = ctx.run_ui(raw_frame(events), |ui| {
                let frame = tour_overlay_ui(ui.ctx(), tour, layout, targets, size);
                combined.completed |= frame.completed;
                combined.try_demo |= frame.try_demo;
                combined.acted |= frame.acted;
            });
            output.drop_without_applying_deltas();
        }
        combined
    }

    #[test]
    fn overlay_click_navigation_skip_finish_and_try_it() {
        let ctx = egui::Context::default();
        let mut tour = TourState::default();
        tour.start();
        let mut size = default_callout_size();
        let targets = TourTargets::new();

        let _ = click_overlay_label(
            &ctx,
            &mut tour,
            LayoutMode::Rail,
            &targets,
            &mut size,
            "Next",
        );
        assert_eq!(tour.step, 1, "Next advances to the demo step");
        assert!(tour.active);

        let _ = click_overlay_label(
            &ctx,
            &mut tour,
            LayoutMode::Rail,
            &targets,
            &mut size,
            "Back",
        );
        assert_eq!(tour.step, 0, "Back returns to the previous step");
        let _ = click_overlay_label(
            &ctx,
            &mut tour,
            LayoutMode::Rail,
            &targets,
            &mut size,
            "Next",
        );
        assert_eq!(tour.step, 1);

        // Try it: reports demo action without advancing or auto-running.
        let try_result = click_overlay_label(
            &ctx,
            &mut tour,
            LayoutMode::Rail,
            &targets,
            &mut size,
            "Try it",
        );
        assert!(try_result.try_demo, "Try it reports demo input");
        assert_eq!(tour.step, 1, "Try it does not advance the step");
        assert!(tour.active);

        // Skip: completes and deactivates.
        let skip_result = click_overlay_label(
            &ctx,
            &mut tour,
            LayoutMode::Rail,
            &targets,
            &mut size,
            "Skip",
        );
        assert!(skip_result.completed, "Skip reports completion");
        assert!(!tour.active);

        // Finish on the last step: completes and deactivates.
        tour.start();
        tour.step = 7;
        let finish_result = click_overlay_label(
            &ctx,
            &mut tour,
            LayoutMode::Desk,
            &targets,
            &mut size,
            "Finish",
        );
        assert!(finish_result.completed, "Finish reports completion");
        assert!(!tour.active);
    }

    #[test]
    fn overlay_result_reports_state_changes_for_focus_and_repaint() {
        let none = TourOverlayResult::default();
        assert!(!none.changed_state());
        assert!(TourOverlayResult {
            acted: true,
            ..Default::default()
        }
        .changed_state());
        assert!(TourOverlayResult {
            completed: true,
            ..Default::default()
        }
        .changed_state());
        assert!(TourOverlayResult {
            try_demo: true,
            ..Default::default()
        }
        .changed_state());
    }

    #[test]
    fn overlay_click_action_requests_repaint() {
        let ctx = egui::Context::default();
        let mut tour = TourState::default();
        tour.start();
        let mut size = default_callout_size();
        let targets = TourTargets::new();

        let (_, texts) =
            render_overlay_once(&ctx, &mut tour, LayoutMode::Rail, &targets, &mut size);
        let pos = texts
            .iter()
            .find(|(text, _)| text == "Next")
            .map(|(_, rect)| rect.center())
            .expect("Next button");
        let mut saw_change = false;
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
        ] {
            let mut result = TourOverlayResult::default();
            let output = ctx.run_ui(raw_frame(events), |ui| {
                result =
                    tour_overlay_ui(ui.ctx(), &mut tour, LayoutMode::Rail, &targets, &mut size);
            });
            let requested = ctx.requested_repaint_last_pass();
            output.drop_without_applying_deltas();
            if result.changed_state() {
                saw_change = true;
                assert!(requested, "overlay state mutation must request a repaint");
            }
        }
        assert!(saw_change, "Next click should report a state change");
        assert_eq!(tour.step, 1, "Next click advanced the tour");
    }

    #[test]
    fn overlay_backdrop_does_not_block_clicks_underneath() {
        let ctx = egui::Context::default();
        let mut tour = TourState::default();
        tour.start();
        let mut size = default_callout_size();
        let mut targets = TourTargets::new();
        // Put the target in the top-left so the centered callout doesn't cover
        // the button we click underneath.
        targets.insert(
            TourTarget::Header,
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 40.0)),
        );
        let mut clicked = false;

        let render = |ctx: &egui::Context,
                      tour: &mut TourState,
                      size: &mut egui::Vec2,
                      clicked: &mut bool,
                      events: Vec<egui::Event>| {
            let output = ctx.run_ui(raw_frame(events), |ui| {
                let button_rect =
                    egui::Rect::from_min_size(egui::pos2(20.0, 540.0), egui::vec2(120.0, 32.0));
                let response = ui.put(button_rect, egui::Button::new("Cancel"));
                if response.clicked() {
                    *clicked = true;
                }
                let _ = tour_overlay_ui(ui.ctx(), tour, LayoutMode::Rail, &targets, size);
            });
            output.drop_without_applying_deltas();
        };

        render(&ctx, &mut tour, &mut size, &mut clicked, vec![]);
        let pos = egui::pos2(80.0, 556.0);
        render(
            &ctx,
            &mut tour,
            &mut size,
            &mut clicked,
            vec![egui::Event::PointerMoved(pos)],
        );
        render(
            &ctx,
            &mut tour,
            &mut size,
            &mut clicked,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        render(
            &ctx,
            &mut tour,
            &mut size,
            &mut clicked,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(
            clicked,
            "underlying button must stay clickable through backdrop"
        );
    }
}
