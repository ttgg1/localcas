use super::{
    backdrop_color, callout_rect, highlight_color, highlight_rect, steps_for_layout, TourState,
    TourTargets,
};
use crate::app::scheme::paint_row_focus;
use crate::app::state::LayoutMode;

/// Ignore sub-pixel layout jitter when deciding whether the measured callout
/// size has settled; a stable size must not keep requesting repaints.
const CALLOUT_SIZE_EPSILON: f32 = 0.5;
const CALLOUT_BORDER_WIDTH: f32 = 1.5;
const CALLOUT_PADDING_X: i8 = 14;
const CALLOUT_PADDING_Y: i8 = 12;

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

fn tour_button(ui: &mut egui::Ui, enabled: bool, label: &str, tooltip: &str) -> egui::Response {
    let response = ui
        .add_enabled(enabled, egui::Button::new(label))
        .on_hover_text(tooltip);
    if response.has_focus() {
        let corner_radius = ui.visuals().widgets.inactive.corner_radius;
        paint_row_focus(ui, &response, response.rect, corner_radius, false);
    }
    response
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
    let accessible_progress = format!("Step {} of {}: {}", step_index + 1, steps.len(), step.title);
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
        .role(egui::accesskit::Role::Region)
        .accessible_name("Guided tour")
        .show(ctx, |ui| {
            ui.set_min_width(card_width);
            ui.set_max_width(card_width);
            egui::Frame::new()
                .fill(visuals.window_fill)
                .stroke(egui::Stroke::new(CALLOUT_BORDER_WIDTH, accent))
                .corner_radius(8)
                .inner_margin(egui::Margin::symmetric(
                    CALLOUT_PADDING_X,
                    CALLOUT_PADDING_Y,
                ))
                .show(ui, |ui| {
                    // Frame padding and stroke are part of the outer callout
                    // size, so subtract them from the content width. Without
                    // this, each measured pass adds the stroke width again and
                    // the callout keeps growing instead of settling.
                    let content_width = card_width
                        - 2.0 * f32::from(CALLOUT_PADDING_X)
                        - 2.0 * CALLOUT_BORDER_WIDTH;
                    ui.set_width(content_width.max(1.0));
                    ui.horizontal(|ui| {
                        ui.weak("Guided tour");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.strong(progress.as_str()).widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::accesskit::Role::Status,
                                    true,
                                    accessible_progress.as_str(),
                                )
                            });
                        });
                    });
                    ui.add_space(2.0);
                    ui.label(egui::RichText::new(step.title).strong().size(16.0));
                    ui.add_space(2.0);
                    ui.add(egui::Label::new(step.body).wrap());

                    if let Some(demo) = step.demo_input {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            if tour_button(
                                ui,
                                true,
                                "Try it",
                                "Load the demo into the editor and focus it without running it (Alt+T)",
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
                        if tour_button(ui, step_index > 0, "Back", "Previous step (Alt+Left)")
                            .clicked()
                        {
                            back = true;
                        }
                        if last_step {
                            if tour_button(ui, true, "Finish", "Finish tour (Alt+Right)").clicked() {
                                finish = true;
                            }
                        } else if tour_button(ui, true, "Next", "Next step (Alt+Right)").clicked() {
                            next = true;
                        }
                        if tour_button(ui, true, "Skip", "Skip tour (Esc)").clicked() {
                            skip = true;
                        }
                    });
                });
        });

    let measured = callout_response.response.rect.size();
    if measured.x > 0.0 && measured.y > 0.0 {
        let size_changed = (measured.x - callout_size.x).abs() > CALLOUT_SIZE_EPSILON
            || (measured.y - callout_size.y).abs() > CALLOUT_SIZE_EPSILON;
        if size_changed {
            *callout_size = measured;
            // Event-driven eframe won't repaint the callout at its measured
            // size/position until the next input event unless we request one.
            ctx.request_repaint();
        }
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
