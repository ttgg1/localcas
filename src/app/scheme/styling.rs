use super::definitions::ColorScheme;
use crate::cas::PlotStyle;
use crate::render::MathStyle;

/// sRGB channel to linear light, the WCAG relative-luminance transfer curve.
fn linearize(channel: u8) -> f32 {
    let channel = channel as f32 / 255.0;
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG relative luminance of an opaque sRGB color.
fn relative_luminance(color: [u8; 3]) -> f32 {
    0.2126 * linearize(color[0]) + 0.7152 * linearize(color[1]) + 0.0722 * linearize(color[2])
}

/// Pick white or black text for an accent background by WCAG contrast.
///
/// Compares white (`1.05 / (L + 0.05)`) against black (`(L + 0.05) / 0.05`)
/// and returns whichever has the higher contrast ratio. The worse of the two
/// possible outcomes is always at least ~4.58:1, clearing WCAG AA (4.5:1).
pub fn selection_text_color(accent: [u8; 3]) -> egui::Color32 {
    let luminance = relative_luminance(accent);
    let on_white = 1.05 / (luminance + 0.05);
    let on_black = (luminance + 0.05) / 0.05;
    if on_white >= on_black {
        egui::Color32::WHITE
    } else {
        egui::Color32::BLACK
    }
}

pub fn color32(color: [u8; 3]) -> egui::Color32 {
    egui::Color32::from_rgb(color[0], color[1], color[2])
}

fn blend_rgb(a: [u8; 3], b: [u8; 3], amount: f32) -> [u8; 3] {
    let mix = |x: u8, y: u8| {
        (x as f32 * (1.0 - amount) + y as f32 * amount)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    [mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2])]
}

fn contrast_ratio(a: [u8; 3], b: [u8; 3]) -> f32 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Return `color`, adjusted toward white or black if needed, until it clears
/// `min_contrast` against `background`.
fn readable_on_color(color: [u8; 3], background: [u8; 3], min_contrast: f32) -> [u8; 3] {
    if contrast_ratio(color, background) >= min_contrast {
        return color;
    }
    let target = if relative_luminance(background) < 0.5 {
        [255, 255, 255]
    } else {
        [0, 0, 0]
    };
    for step in 1..=20 {
        let candidate = blend_rgb(color, target, step as f32 / 20.0);
        if contrast_ratio(candidate, background) >= min_contrast {
            return candidate;
        }
    }
    target
}

/// Semantic status-dot colors for a scheme.
///
/// Green/plot/pending/error are derived from the scheme palette (or a
/// scheme-tinted semantic color) and contrast-corrected against the scheme's
/// panel background so dots remain legible in every theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusColors {
    pub pending: egui::Color32,
    pub success: egui::Color32,
    pub plot: egui::Color32,
    pub error: egui::Color32,
    pub cancelled: egui::Color32,
}

pub fn status_colors(scheme: &ColorScheme) -> StatusColors {
    let background = scheme.ui.background;
    let success_base = blend_rgb([0x5c, 0xb8, 0x6d], scheme.ui.accent, 0.2);
    StatusColors {
        pending: color32(readable_on_color(scheme.ui.warning, background, 4.5)),
        success: color32(readable_on_color(success_base, background, 4.5)),
        plot: color32(readable_on_color(
            scheme.plot.curve_ramp[0],
            background,
            4.5,
        )),
        error: color32(readable_on_color(scheme.ui.error, background, 4.5)),
        cancelled: color32(readable_on_color(scheme.ui.weak_text, background, 3.0)),
    }
}

/// Blend a resting widget fill away from the accent's luminance by `strength`
/// (0..=1).
///
/// Hovered and active fills move toward black beneath a bright accent and
/// toward white beneath a dark accent. This keeps accent labels readable on
/// every button state while the accent stroke marks hover/active feedback.
fn feedback_fill(base: egui::Color32, accent: egui::Color32, strength: f32) -> egui::Color32 {
    let base_rgb = [base.r(), base.g(), base.b()];
    let accent_rgb = [accent.r(), accent.g(), accent.b()];
    let target = if relative_luminance(base_rgb) < relative_luminance(accent_rgb) {
        [0, 0, 0]
    } else {
        [255, 255, 255]
    };
    let mixed = blend_rgb(base_rgb, target, strength);
    egui::Color32::from_rgb(mixed[0], mixed[1], mixed[2])
}

/// Stroke width in points for keyboard focus rings painted on custom rows.
pub const ROW_FOCUS_STROKE_WIDTH: f32 = 2.0;

/// Paint a scheme-aware keyboard focus ring on a custom interactive row.
///
/// Unselected rows use the scheme accent; selected rows use the scheme's
/// selection text color so the ring stays legible on the selection fill. The
/// ring is painted inside `rect` and never changes row fill, text colors, or
/// layout.
pub fn paint_row_focus(
    ui: &egui::Ui,
    response: &egui::Response,
    rect: egui::Rect,
    corner_radius: impl Into<egui::CornerRadius>,
    selected: bool,
) {
    if !response.has_focus() {
        return;
    }
    let visuals = ui.visuals();
    let color = if selected {
        visuals.selection.stroke.color
    } else {
        visuals.widgets.active.bg_stroke.color
    };
    ui.painter().rect_stroke(
        rect,
        corner_radius,
        egui::Stroke::new(ROW_FOCUS_STROKE_WIDTH, color),
        egui::StrokeKind::Inside,
    );
}

/// Apply accessible semantics to a custom-painted interactive row.
///
/// Call before [`egui::Response::on_hover_text`] so the row's AccessKit node
/// exists before hover descriptions are attached. `selected` sets AccessKit's
/// explicit `selected` property directly; egui's `WidgetInfo::selected` maps
/// to `toggled` instead.
pub fn accessible_row_info(
    ui: &egui::Ui,
    response: &egui::Response,
    role: egui::accesskit::Role,
    label: impl Into<String>,
    description: impl Into<String>,
    selected: Option<bool>,
) {
    let label = label.into();
    let info_label = label.clone();
    response
        .widget_info(|| egui::WidgetInfo::labeled(role, response.enabled(), info_label.clone()));
    let description = description.into();
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_description(description);
        if let Some(selected) = selected {
            node.set_selected(selected);
        }
    });
}

/// Create a child UI for a custom row whose visual labels are hidden from
/// AccessKit, avoiding duplicate screen-reader output under the row node.
///
/// The child is attached to the row's AccessKit node; hiding that container
/// hides its label descendants from assistive technologies.
pub fn accessible_row_child(
    ui: &mut egui::Ui,
    response: &egui::Response,
    builder: egui::UiBuilder,
) -> egui::Ui {
    let child = ui.new_child(builder.accessibility_parent(response.id));
    let id = child.unique_id();
    child
        .ctx()
        .accesskit_node_builder(id, |node| node.set_hidden());
    child
}

/// Apply a scheme to the egui context's dark and light styles.
///
/// Idempotent: called every frame from the active scheme.
pub fn apply_visuals(ctx: &egui::Context, scheme: &ColorScheme) {
    ctx.set_theme(if scheme.dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });

    let ui = &scheme.ui;
    let rounding = egui::CornerRadius::same(ui.rounding);
    let text = color32(ui.text);
    let accent = color32(ui.accent);
    let selection = color32(ui.selection);
    let selection_text = selection_text_color(ui.selection);
    let widget_fill = color32(ui.widget_fill);
    let widget_stroke = egui::Stroke::new(1.0, color32(ui.widget_stroke));
    let text_stroke = egui::Stroke::new(1.0, text);
    let hover_fill = feedback_fill(widget_fill, accent, 0.35);
    let active_fill = feedback_fill(widget_fill, accent, 0.70);

    ctx.all_styles_mut(|style| {
        let mut visuals = if scheme.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.dark_mode = scheme.dark;
        visuals.override_text_color = Some(text);
        visuals.weak_text_color = Some(color32(ui.weak_text));
        visuals.panel_fill = color32(ui.background);
        visuals.window_fill = color32(ui.background);
        visuals.window_stroke = widget_stroke;
        visuals.faint_bg_color = color32(ui.surface);
        visuals.extreme_bg_color = color32(ui.input_bg);
        visuals.text_edit_bg_color = Some(color32(ui.input_bg));
        visuals.selection.bg_fill = selection;
        visuals.selection.stroke = egui::Stroke::new(1.0, selection_text);
        visuals.hyperlink_color = accent;
        visuals.warn_fg_color = color32(ui.warning);
        visuals.error_fg_color = color32(ui.error);
        visuals.window_corner_radius = rounding;
        visuals.menu_corner_radius = rounding;
        visuals.text_cursor.stroke.color = accent;

        visuals.widgets.noninteractive.bg_fill = color32(ui.background);
        visuals.widgets.noninteractive.weak_bg_fill = color32(ui.surface);
        visuals.widgets.noninteractive.bg_stroke = widget_stroke;
        visuals.widgets.noninteractive.fg_stroke = text_stroke;
        visuals.widgets.noninteractive.corner_radius = rounding;

        visuals.widgets.inactive.bg_fill = widget_fill;
        visuals.widgets.inactive.weak_bg_fill = widget_fill;
        visuals.widgets.inactive.bg_stroke = widget_stroke;
        visuals.widgets.inactive.fg_stroke = text_stroke;
        visuals.widgets.inactive.corner_radius = rounding;

        visuals.widgets.hovered.bg_fill = hover_fill;
        visuals.widgets.hovered.weak_bg_fill = hover_fill;
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, accent);
        visuals.widgets.hovered.fg_stroke = text_stroke;
        visuals.widgets.hovered.corner_radius = rounding;

        visuals.widgets.active.bg_fill = active_fill;
        visuals.widgets.active.weak_bg_fill = active_fill;
        visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, accent);
        visuals.widgets.active.fg_stroke = text_stroke;
        visuals.widgets.active.corner_radius = rounding;

        visuals.widgets.open.bg_fill = color32(ui.surface);
        visuals.widgets.open.weak_bg_fill = color32(ui.surface);
        visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, accent);
        visuals.widgets.open.fg_stroke = text_stroke;
        visuals.widgets.open.corner_radius = rounding;

        style.visuals = visuals;
        style.spacing.item_spacing = egui::vec2(8.0, 4.0);
        style.spacing.button_padding = egui::vec2(8.0, 2.0);
        style
            .text_styles
            .entry(egui::TextStyle::Body)
            .or_insert_with(|| egui::FontId::proportional(13.0));
        style
            .text_styles
            .entry(egui::TextStyle::Button)
            .or_insert_with(|| egui::FontId::proportional(13.0));
        style
            .text_styles
            .entry(egui::TextStyle::Monospace)
            .or_insert_with(|| egui::FontId::monospace(13.0));
        style
            .text_styles
            .entry(egui::TextStyle::Heading)
            .or_insert_with(|| egui::FontId::proportional(18.0));
        style
            .text_styles
            .entry(egui::TextStyle::Small)
            .or_insert_with(|| egui::FontId::proportional(9.0));
    });
}

/// Convert a device pixel ratio (`ctx.pixels_per_point()`) into RaTeX's
/// `scale_percent` (clamped to the 1..=1600 percent range RaTeX accepts).
pub fn scale_percent_for_dpr(pixels_per_point: f32) -> u32 {
    let dpr = if pixels_per_point.is_finite() && pixels_per_point > 0.0 {
        pixels_per_point
    } else {
        1.0
    };
    (dpr * 100.0).round().clamp(1.0, 1600.0) as u32
}

/// Math render style for a scheme: default size, scheme foreground color, and
/// rasterization scale matching the display's device pixel ratio.
pub fn math_style(scheme: &ColorScheme, pixels_per_point: f32) -> MathStyle {
    MathStyle {
        font_size: 24,
        color: scheme.math_color,
        scale_percent: scale_percent_for_dpr(pixels_per_point),
    }
}

/// Plot request style for a scheme: first ramp color and plot palette.
pub fn plot_style(scheme: &ColorScheme) -> PlotStyle {
    let plot = &scheme.plot;
    PlotStyle {
        background: plot.background,
        curve: plot.curve_ramp[0],
        axes: plot.axes,
        axes_label: plot.axes_label,
        tick_label: plot.tick_label,
        grid: plot.grid,
        grid_width: plot.grid_width,
        axes_width: plot.axes_width,
    }
}
