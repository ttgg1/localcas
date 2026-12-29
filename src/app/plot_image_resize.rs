use std::collections::HashMap;

use super::scheme::{color32, paint_row_focus};

/// Minimum width of a resized plot picture, unless the default is smaller.
pub const PLOT_IMAGE_MIN_WIDTH: f32 = 96.0;
/// Minimum height of a resized plot picture, unless the default is smaller.
pub const PLOT_IMAGE_MIN_HEIGHT: f32 = 64.0;
/// Maximum width of a resized plot picture (narrow layouts clamp lower).
pub const PLOT_IMAGE_MAX_WIDTH: f32 = 960.0;
/// Maximum height of a resized plot picture.
pub const PLOT_IMAGE_MAX_HEIGHT: f32 = 640.0;
/// Keyboard resize step in points.
pub const PLOT_IMAGE_RESIZE_STEP: f32 = 32.0;
/// Visible bottom-right corner resize handle size in points.
pub const PLOT_IMAGE_HANDLE_SIZE: f32 = 22.0;
/// Accessible label for the plot picture resize handle.
pub const PLOT_IMAGE_HANDLE_LABEL: &str = "Resize plot image";
/// Visible label for the reset action shown after resizing a plot picture.
pub const PLOT_IMAGE_RESET_LABEL: &str = "Reset plot size";

/// Session-local resize width for one history entry's plot picture.
///
/// Only the width is stored; height always follows the texture aspect ratio.
/// This state is never persisted to history, export, or the plot cache.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotImageResize {
    pub width: f32,
}

/// Session-local per-entry plot picture resize state.
pub type PlotImageResizes = HashMap<u64, PlotImageResize>;

/// Resolved geometry for one plot picture rendering pass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PlotImageGeometry {
    pub size: egui::Vec2,
    pub aspect: f32,
    pub min_width: f32,
    pub max_width: f32,
    pub resized: bool,
}

/// Resolve the displayed plot image size, preserving the texture aspect ratio.
///
/// Default sizing matches the legacy `Image::from_texture(...).max_size(...)`
/// behavior: shrink only when the natural image exceeds the available column
/// width or `max_plot_height`. Explicit resize state is clamped to sensible
/// minimum/maximum dimensions and always clamped to the current column width so
/// narrow layouts stay readable; the stored width is not overwritten by layout
/// clamping, so switching back to a wide layout restores it.
pub(super) fn plot_image_geometry(
    natural_size: egui::Vec2,
    available_width: f32,
    max_plot_height: f32,
    resize: Option<PlotImageResize>,
) -> PlotImageGeometry {
    let natural_width = if natural_size.x.is_finite() && natural_size.x > 0.0 {
        natural_size.x
    } else {
        1.0
    };
    let natural_height = if natural_size.y.is_finite() && natural_size.y > 0.0 {
        natural_size.y
    } else {
        1.0
    };
    let aspect = natural_width / natural_height;
    let available_width = if available_width.is_finite() && available_width > 0.0 {
        available_width
    } else {
        1.0
    };
    let max_default_height = if max_plot_height.is_finite() {
        max_plot_height.clamp(40.0, 320.0)
    } else {
        320.0
    };
    let default_scale = 1.0_f32
        .min(available_width / natural_width)
        .min(max_default_height / natural_height);
    let default_width = natural_width * default_scale;
    let default_height = default_width / aspect;

    // Keep the legacy default rendering reachable even for unusually large
    // natural images or short wide plots that exceed the standard resize caps.
    let max_width_cap = PLOT_IMAGE_MAX_WIDTH.max(default_width);
    let max_height_cap = PLOT_IMAGE_MAX_HEIGHT.max(default_height);
    let max_width = available_width
        .min(max_width_cap)
        .min(max_height_cap * aspect)
        .max(default_width);
    let min_width = PLOT_IMAGE_MIN_WIDTH
        .max(PLOT_IMAGE_MIN_HEIGHT * aspect)
        .min(default_width)
        .min(max_width)
        .max(1.0);

    let (width, resized) = match resize {
        Some(resize) if resize.width.is_finite() && resize.width > 0.0 => {
            (resize.width.clamp(min_width, max_width), true)
        }
        _ => (default_width, false),
    };
    PlotImageGeometry {
        size: egui::vec2(width, width / aspect),
        aspect,
        min_width,
        max_width,
        resized,
    }
}

/// Stable widget id for one entry's plot picture resize handle.
pub(super) fn plot_resize_handle_id(entry_id: u64) -> egui::Id {
    egui::Id::unique(("localcas_plot_resize_handle", entry_id))
}

fn plot_resize_drag_start_id(entry_id: u64) -> egui::Id {
    egui::Id::unique(("localcas_plot_resize_drag_start", entry_id))
}

/// Render the background frame, resizable plot image, and interactive corner
/// handle. Dragging, arrow keys, and reset only update `resizes`; they never
/// touch history, selection, editor input, exports, or the worker.
pub(super) fn show_resizable_plot_image(
    ui: &mut egui::Ui,
    entry_id: u64,
    handle: &egui::TextureHandle,
    background: [u8; 3],
    max_plot_height: f32,
    resizes: &mut PlotImageResizes,
) {
    let natural = handle.resolution_vec2();
    let available_width = ui.available_width().max(1.0);
    let geometry = plot_image_geometry(
        natural,
        available_width,
        max_plot_height,
        resizes.get(&entry_id).copied(),
    );
    let mut update_width = None;
    let mut reset = false;

    egui::Frame::new()
        .fill(color32(background))
        .corner_radius(4)
        .inner_margin(egui::Margin::same(0))
        .show(ui, |ui| {
            let image = egui::Image::from_texture(handle).fit_to_exact_size(geometry.size);
            let image_rect = ui.add(image).rect;
            let handle_size = PLOT_IMAGE_HANDLE_SIZE
                .min(image_rect.width())
                .min(image_rect.height())
                .max(1.0);
            let handle_rect = egui::Rect::from_min_size(
                egui::pos2(
                    image_rect.max.x - handle_size,
                    image_rect.max.y - handle_size,
                ),
                egui::vec2(handle_size, handle_size),
            );
            let response = ui.interact(
                handle_rect,
                plot_resize_handle_id(entry_id),
                egui::Sense::click_and_drag(),
            );
            let size_label = format!(
                "{} × {}",
                geometry.size.x.round() as i32,
                geometry.size.y.round() as i32
            );
            let instructions = "Drag to resize the plot picture (aspect ratio preserved), or use arrow keys when focused. Double-click, Enter, Home, or Reset plot size restores the default size.";
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::accesskit::Role::Button,
                    response.enabled(),
                    PLOT_IMAGE_HANDLE_LABEL,
                )
            });
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_description(format!(
                    "Current size: {size_label}. {instructions}"
                ));
            });
            let response = response
                .on_hover_cursor(egui::CursorIcon::ResizeNwSe)
                .on_hover_text(format!("{instructions} Current size: {size_label}."));

            if response.has_focus() {
                // Keep arrow keys for resizing instead of egui directional focus
                // traversal; Tab still moves focus normally.
                ui.memory_mut(|memory| {
                    memory.set_focus_lock_filter(
                        response.id,
                        egui::EventFilter {
                            tab: false,
                            horizontal_arrows: true,
                            vertical_arrows: true,
                            escape: false,
                        },
                    );
                });
            }
            if response.clicked() {
                response.request_focus();
            }
            if response.double_clicked() {
                reset = true;
            }
            let drag_start_key = plot_resize_drag_start_id(entry_id);
            if response.drag_started() {
                ui.ctx()
                    .data_mut(|data| data.insert_temp(drag_start_key, geometry.size.x));
            }
            if response.dragged() {
                let total = response.total_drag_delta().unwrap_or(egui::Vec2::ZERO);
                let vertical_aspect_delta = total.y * geometry.aspect;
                let delta_width = if total.x.abs() >= vertical_aspect_delta.abs() {
                    total.x
                } else {
                    vertical_aspect_delta
                };
                let start_width = ui
                    .ctx()
                    .data(|data| data.get_temp::<f32>(drag_start_key))
                    .unwrap_or(geometry.size.x);
                let width = (start_width + delta_width)
                    .clamp(geometry.min_width, geometry.max_width);
                update_width = Some(width);
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                ui.ctx().request_repaint();
            }
            if response.drag_stopped() {
                ui.ctx()
                    .data_mut(|data| data.remove::<f32>(drag_start_key));
            }
            if response.has_focus() {
                let (grow, shrink, keyboard_reset) = ui.input_mut(|input| {
                    let grow = input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight)
                        || input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp);
                    let shrink = input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft)
                        || input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown);
                    let keyboard_reset =
                        input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                            || input.consume_key(egui::Modifiers::NONE, egui::Key::Home)
                            || input.consume_key(egui::Modifiers::NONE, egui::Key::Space);
                    (grow, shrink, keyboard_reset)
                });
                if keyboard_reset {
                    reset = true;
                } else if grow || shrink {
                    let delta = if grow {
                        PLOT_IMAGE_RESIZE_STEP
                    } else {
                        -PLOT_IMAGE_RESIZE_STEP
                    };
                    let width = (geometry.size.x + delta)
                        .clamp(geometry.min_width, geometry.max_width);
                    update_width = Some(width);
                    ui.ctx().request_repaint();
                }
            }

            paint_plot_resize_handle(ui, &response, handle_rect);
        });

    if reset {
        resizes.remove(&entry_id);
    } else if let Some(width) = update_width {
        resizes.insert(entry_id, PlotImageResize { width });
    }
}

fn paint_plot_resize_handle(ui: &egui::Ui, response: &egui::Response, rect: egui::Rect) {
    let visuals = ui.visuals();
    let active = response.dragged() || response.is_pointer_button_down_on();
    let hovered = response.hovered() || response.has_focus();
    let fill = if active {
        visuals.widgets.active.bg_fill
    } else if hovered {
        visuals.widgets.hovered.bg_fill
    } else {
        visuals.widgets.inactive.bg_fill
    };
    let stroke = if active || hovered {
        visuals.widgets.hovered.bg_stroke
    } else {
        visuals.widgets.inactive.bg_stroke
    };
    let rounding = egui::CornerRadius::same(3);
    let painter = ui.painter();
    painter.rect(rect, rounding, fill, stroke, egui::StrokeKind::Inside);
    paint_row_focus(ui, response, rect, rounding, false);
    let grip_color = if active || hovered {
        visuals.widgets.active.fg_stroke.color
    } else {
        visuals.widgets.inactive.fg_stroke.color
    };
    let corner = rect.right_bottom();
    for offset in [5.0, 9.0, 13.0] {
        let start = egui::pos2(corner.x - offset, corner.y - 3.0);
        let end = egui::pos2(corner.x - 3.0, corner.y - offset);
        if start.x >= rect.min.x
            && start.y >= rect.min.y
            && end.x >= rect.min.x
            && end.y >= rect.min.y
        {
            painter.line_segment([start, end], egui::Stroke::new(1.5, grip_color));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_geometry_matches_legacy_shrink_to_fit_policy() {
        let geometry = plot_image_geometry(egui::vec2(500.0, 350.0), 800.0, 320.0, None);
        assert!((geometry.size.x - 500.0 * 320.0 / 350.0).abs() < 0.01);
        assert!((geometry.size.y - 320.0).abs() < 0.01);
        assert!(!geometry.resized);

        // Smaller natural images are not upscaled by default.
        let small = plot_image_geometry(egui::vec2(200.0, 100.0), 800.0, 320.0, None);
        assert_eq!(small.size, egui::vec2(200.0, 100.0));
        assert!(!small.resized);
    }

    #[test]
    fn resize_geometry_clamps_min_max_and_preserves_aspect() {
        let natural = egui::vec2(500.0, 350.0);
        let geometry = plot_image_geometry(
            natural,
            800.0,
            320.0,
            Some(PlotImageResize { width: 10_000.0 }),
        );
        assert!(geometry.resized);
        assert!((geometry.size.x - 800.0).abs() < 0.01);
        assert!((geometry.size.x / geometry.size.y - natural.x / natural.y).abs() < 0.001);
        assert!(geometry.size.x >= geometry.min_width);
        assert!(geometry.size.x <= geometry.max_width);

        let tiny = plot_image_geometry(natural, 800.0, 320.0, Some(PlotImageResize { width: 1.0 }));
        assert!((tiny.size.x - tiny.min_width).abs() < 0.01);
        assert!(tiny.size.x >= PLOT_IMAGE_MIN_WIDTH);
        assert!(tiny.size.y >= PLOT_IMAGE_MIN_HEIGHT - 0.01);

        let capped = plot_image_geometry(
            natural,
            2_000.0,
            320.0,
            Some(PlotImageResize { width: 10_000.0 }),
        );
        let expected_max_width =
            PLOT_IMAGE_MAX_WIDTH.min(PLOT_IMAGE_MAX_HEIGHT * natural.x / natural.y);
        assert!((capped.size.x - expected_max_width).abs() < 0.01);
        assert!((capped.size.y - PLOT_IMAGE_MAX_HEIGHT).abs() < 0.01);
    }

    #[test]
    fn narrow_layout_clamps_effective_width_without_losing_requested_width() {
        let natural = egui::vec2(500.0, 350.0);
        let narrow = plot_image_geometry(
            natural,
            220.0,
            320.0,
            Some(PlotImageResize { width: 600.0 }),
        );
        assert!((narrow.size.x - 220.0).abs() < 0.01);
        assert!(narrow.resized);

        let wide = plot_image_geometry(
            natural,
            800.0,
            320.0,
            Some(PlotImageResize { width: 600.0 }),
        );
        assert!((wide.size.x - 600.0).abs() < 0.01);
    }
}
