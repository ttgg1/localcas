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
        body: "This header shows the localcas logo, the Sage status pill, and quick buttons for Help, Examples, and Settings. The status pill reports the Sage connection, and an error pill opens Settings when clicked or activated with Enter or Space. Header notices wrap below the top row, and replay warnings show Warning severity with a focusable Dismiss button. Keyboard: Alt+Left and Alt+Right move between steps, Alt+T loads a demo on the Try it step, Esc skips, and Tab reaches the callout buttons; the tour never traps focus, and ending or skipping it returns focus to the editor.",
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
        title: "Enter evaluates, Ctrl+Space opens assist, Tab accepts",
        body: "Press Enter to evaluate, queuing behind any running calculation. Typing # opens the constants picker, and unit( or to opens unit pickers. Ctrl+Space opens the completion popup or unit assist when no popup is open; while it is open, Tab or a click accepts the highlighted row and Shift+Tab or Up/Down move the selection. With no popup open, Tab/Shift+Tab move keyboard focus out of the editor. Escape dismisses the popup before clearing the input and Enter always evaluates.",
        demo_input: None,
    },
    TourStep {
        id: "rail-results-history",
        target: TourTarget::RailHistory,
        title: "Results, history, and copy actions",
        body: "Each calculation appears in the history with its typeset result. Rail history cards expose accessible outcome status text and detail only, with no visible glyph or selectable row; browser rows are keyboard-focusable with full accessible labels and selected state. Result cards offer Copy LaTeX, Copy Typst, Copy Sage, and Copy text actions, each showing brief visible and accessible confirmation without changing focus or selection; Cancel stops a running calculation or background export.",
        demo_input: None,
    },
    TourStep {
        id: "rail-help-templates",
        target: TourTarget::HelpPanel,
        title: "Contextual help, examples, and templates",
        body: "The help rail follows the construct under your cursor with contextual help, clickable examples that load without running, and templates that insert snippets with the cursor in the first blank. Browse examples, Formula collection, and Constants catalog open the browser.",
        demo_input: None,
    },
    TourStep {
        id: "rail-session-vars",
        target: TourTarget::RailHistory,
        title: "Session variables and symbolic constants",
        body: "Assign a value with a = 5 and reuse it in later calculations, or declare a symbolic constant with phi = const. Session variables and constants are available in the suggestion popup and history.",
        demo_input: None,
    },
    TourStep {
        id: "rail-settings-browser",
        target: TourTarget::SettingsButton,
        title: "Settings and the Examples browser",
        body: "Settings switches between the REPL + help rail and Calculator desk layouts, changes the color scheme, sets Sage Python or Pandoc overrides, and configures history export (PDF/Typst/LaTeX, template/preamble, Clean export). The header Examples button opens the Examples and formula browser, including the Constants catalog.",
        demo_input: None,
    },
    TourStep {
        id: "rail-plots-raw-sage",
        target: TourTarget::RailHistory,
        title: "Plots and raw Sage",
        body: "Plot commands such as plot(sin(x)) render scheme-styled plots in history. Drag a plot picture corner handle to resize it or use Reset plot size. Successful plot cards offer Open interactive plot for a separate window with pan/zoom, parameter sliders, series visibility, and copy actions. For anything beyond friendly notation, start a line with sage: to send raw Sage to the shared session.",
        demo_input: None,
    },
];

static DESK_STEPS: [TourStep; 8] = [
    TourStep {
        id: "desk-welcome",
        target: TourTarget::Header,
        title: "Welcome to localcas",
        body: "This header shows the localcas logo, the Sage status pill, and quick buttons for Help, Examples, and Settings. The status pill reports the Sage connection, and an error pill opens Settings when clicked or activated with Enter or Space. Header notices wrap below the top row, and replay warnings show Warning severity with a focusable Dismiss button. Keyboard: Alt+Left and Alt+Right move between steps, Alt+T loads a demo on the Try it step, Esc skips, and Tab reaches the callout buttons; the tour never traps focus, and ending or skipping it returns focus to the editor.",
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
        title: "Enter evaluates, Ctrl+Space opens assist, Tab accepts",
        body: "Press Enter to evaluate, queuing behind any running calculation. Typing # opens the constants picker, and unit( or to opens unit pickers. Ctrl+Space opens the completion popup or unit assist when no popup is open; while it is open, Tab or a click accepts the highlighted row and Shift+Tab or Up/Down move the selection. With no popup open, Tab/Shift+Tab move keyboard focus out of the editor. Escape dismisses the popup before clearing the input and Enter always evaluates.",
        demo_input: None,
    },
    TourStep {
        id: "desk-results-history",
        target: TourTarget::DeskResult,
        title: "Results, history, and copy actions",
        body: "The selected result appears in the result card with its visible distinct non-color-only outcome glyph and accessible status text, plus Copy LaTeX, Copy Typst, Copy Sage, and Copy text actions that show brief visible and accessible confirmation without changing focus or selection. Desk history rows show visible outcome glyphs, and history and browser rows are keyboard-focusable with full accessible labels and selected state. Pick any entry in the left History sidebar; Cancel stops a running calculation or background export.",
        demo_input: None,
    },
    TourStep {
        id: "desk-help-templates",
        target: TourTarget::DeskTemplates,
        title: "Templates, contextual help, and examples",
        body: "Template chips insert common constructs with the cursor in the first blank. The right-hand help drawer (F1) provides contextual help, clickable examples, and collections that open the Examples and formula browser, including the Constants catalog.",
        demo_input: None,
    },
    TourStep {
        id: "desk-session-vars",
        target: TourTarget::DeskHistory,
        title: "Session variables and symbolic constants",
        body: "Assign a value with a = 5 and reuse it later, or declare a symbolic constant with phi = const. Successful assignments and constants appear in the History sidebar and in the suggestion popup.",
        demo_input: None,
    },
    TourStep {
        id: "desk-settings-browser",
        target: TourTarget::SettingsButton,
        title: "Settings and the Examples browser",
        body: "Settings switches between the Calculator desk and REPL + help rail layouts, changes the color scheme, sets Sage Python or Pandoc overrides, and configures history export (PDF/Typst/LaTeX, template/preamble, Clean export). The header Examples button opens the Examples and formula browser, including the Constants catalog.",
        demo_input: None,
    },
    TourStep {
        id: "desk-plots-raw-sage",
        target: TourTarget::DeskResult,
        title: "Plots and raw Sage",
        body: "Plot commands such as plot(sin(x)) render scheme-styled plots in the result card. Drag a plot picture corner handle to resize it or use Reset plot size. Successful plot cards offer Open interactive plot for a separate window with pan/zoom, parameter sliders, series visibility, and copy actions. For anything beyond friendly notation, start a line with sage: to send raw Sage to the shared session.",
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

/// Consume the tour's keyboard shortcuts without taking ordinary typing or
/// Enter away from the editor. `Alt+Left` goes back, `Alt+Right` advances (and
/// finishes on the last step), and `Alt+T` runs Try it on a demo step.
pub fn consume_shortcuts(
    ctx: &egui::Context,
    tour: &mut TourState,
    layout: LayoutMode,
) -> TourOverlayResult {
    let steps = steps_for_layout(layout);
    if !tour.active || steps.is_empty() {
        return TourOverlayResult::default();
    }
    let current = tour.step.min(steps.len() - 1);
    let has_demo = steps
        .get(current)
        .is_some_and(|step| step.demo_input.is_some());
    let can_back = tour.step > 0;
    let (back, next, try_it) = ctx.input_mut(|input| {
        let back = can_back && input.consume_key(egui::Modifiers::ALT, egui::Key::ArrowLeft);
        let next = input.consume_key(egui::Modifiers::ALT, egui::Key::ArrowRight);
        let try_it = has_demo && input.consume_key(egui::Modifiers::ALT, egui::Key::T);
        (back, next, try_it)
    });
    let mut result = TourOverlayResult::default();
    if back {
        tour.back();
        result.acted = true;
    }
    if try_it {
        result.try_demo = true;
        result.acted = true;
    }
    if next {
        result.completed |= tour.next(steps.len());
        result.acted = true;
    }
    result
}

mod overlay;

pub use overlay::{tour_overlay_ui, TourOverlayResult};

#[cfg(test)]
mod tests;
