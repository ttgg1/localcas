//! Named app color schemes and scheme-driven plot styling.

use serde::{Deserialize, Serialize};

use crate::render::MathStyle;

/// Colors that theme the egui chrome for a scheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiPalette {
    /// Window and panel background.
    pub background: [u8; 3],
    /// Grouped cards and faint fills.
    pub surface: [u8; 3],
    /// Text edit and other input backgrounds.
    pub input_bg: [u8; 3],
    /// Resting button/widget fill.
    pub widget_fill: [u8; 3],
    /// Widget borders and separators.
    pub widget_stroke: [u8; 3],
    /// Primary text and math foreground.
    pub text: [u8; 3],
    /// Secondary/weak text.
    pub weak_text: [u8; 3],
    /// Accent for hyperlinks, focus and hover feedback.
    pub accent: [u8; 3],
    /// Selected-item background.
    pub selection: [u8; 3],
    /// Error foreground.
    pub error: [u8; 3],
    /// Warning foreground.
    pub warning: [u8; 3],
    /// Corner rounding in points.
    pub rounding: u8,
}

/// Colors and line widths that drive the plot renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlotPalette {
    pub background: [u8; 3],
    pub grid: [u8; 3],
    pub grid_width: u32,
    pub axes: [u8; 3],
    pub axes_width: u32,
    pub axes_label: [u8; 3],
    pub tick_label: [u8; 3],
    pub curve_ramp: &'static [[u8; 3]],
}

/// A self-contained named color scheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorScheme {
    pub id: &'static str,
    pub name: &'static str,
    pub dark: bool,
    pub ui: UiPalette,
    /// RGBA foreground for live preview and typeset results.
    pub math_color: [u8; 4],
    pub plot: PlotPalette,
}

/// Plot style carried to the Sage worker and stored with plot outcomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlotStyle {
    pub background: [u8; 3],
    pub curve: [u8; 3],
    pub axes: [u8; 3],
    pub axes_label: [u8; 3],
    pub tick_label: [u8; 3],
    pub grid: [u8; 3],
    pub grid_width: u32,
    pub axes_width: u32,
}

const RAMP_DARK_LABORATORY: &[[u8; 3]] = &[
    [0x4c, 0xc9, 0xf0],
    [0xf7, 0x76, 0x8e],
    [0x9e, 0xce, 0x6a],
    [0xbb, 0x9a, 0xf7],
];
const RAMP_WHITE_PAPER: &[[u8; 3]] = &[
    [0x1f, 0x6f, 0xeb],
    [0xd6, 0x32, 0x2f],
    [0x2e, 0x8b, 0x57],
    [0x8e, 0x44, 0xad],
];
const RAMP_HIGH_CONTRAST: &[[u8; 3]] = &[
    [0xff, 0xff, 0x00],
    [0x00, 0xff, 0xff],
    [0xff, 0x66, 0xff],
    [0x66, 0xff, 0x66],
];
const RAMP_TOKYO_NIGHT: &[[u8; 3]] = &[[0x7a, 0xa2, 0xf7], [0xbb, 0x9a, 0xf7], [0x7d, 0xcf, 0xff]];
const RAMP_CATPPUCCIN_MOCHA: &[[u8; 3]] =
    &[[0x89, 0xb4, 0xfa], [0xcb, 0xa6, 0xf7], [0xf5, 0xc2, 0xe7]];
const RAMP_CATPPUCCIN_LATTE: &[[u8; 3]] =
    &[[0x1e, 0x66, 0xf5], [0x88, 0x39, 0xef], [0xea, 0x76, 0xcb]];
const RAMP_NORD: &[[u8; 3]] = &[[0x88, 0xc0, 0xd0], [0x81, 0xa1, 0xc1], [0xa3, 0xbe, 0x8c]];
const RAMP_GRUVBOX_DARK: &[[u8; 3]] = &[[0xfa, 0xbd, 0x2f], [0x83, 0xa5, 0x98], [0xfb, 0x49, 0x34]];
const RAMP_SOLARIZED_LIGHT: &[[u8; 3]] =
    &[[0x26, 0x8b, 0xd2], [0x2a, 0xa1, 0x98], [0x85, 0x99, 0x00]];
const RAMP_DRACULA: &[[u8; 3]] = &[[0xff, 0x79, 0xc6], [0xbd, 0x93, 0xf9], [0x8b, 0xe9, 0xfd]];
const RAMP_ONE_DARK: &[[u8; 3]] = &[[0x61, 0xaf, 0xef], [0xc6, 0x78, 0xdd], [0x56, 0xb6, 0xc2]];
const RAMP_MONOKAI: &[[u8; 3]] = &[[0xf9, 0x26, 0x72], [0xfd, 0x97, 0x1f], [0xe6, 0xdb, 0x74]];

#[allow(clippy::too_many_arguments)]
const fn ui_palette(
    background: [u8; 3],
    surface: [u8; 3],
    input_bg: [u8; 3],
    widget_fill: [u8; 3],
    widget_stroke: [u8; 3],
    text: [u8; 3],
    weak_text: [u8; 3],
    accent: [u8; 3],
    error: [u8; 3],
    warning: [u8; 3],
    rounding: u8,
) -> UiPalette {
    UiPalette {
        background,
        surface,
        input_bg,
        widget_fill,
        widget_stroke,
        text,
        weak_text,
        accent,
        selection: accent,
        error,
        warning,
        rounding,
    }
}

#[allow(clippy::too_many_arguments)]
const fn plot_palette(
    background: [u8; 3],
    grid: [u8; 3],
    grid_width: u32,
    axes: [u8; 3],
    axes_width: u32,
    axes_label: [u8; 3],
    tick_label: [u8; 3],
    curve_ramp: &'static [[u8; 3]],
) -> PlotPalette {
    PlotPalette {
        background,
        grid,
        grid_width,
        axes,
        axes_width,
        axes_label,
        tick_label,
        curve_ramp,
    }
}

static SCHEMES: [ColorScheme; 12] = [
    ColorScheme {
        id: "dark_laboratory",
        name: "Dark Laboratory",
        dark: true,
        ui: ui_palette(
            [27, 27, 31],
            [36, 37, 43],
            [17, 17, 21],
            [48, 48, 56],
            [72, 72, 84],
            [235, 235, 235],
            [163, 163, 176],
            [60, 150, 230],
            [255, 107, 107],
            [255, 183, 77],
            6,
        ),
        math_color: [235, 235, 235, 255],
        plot: plot_palette(
            [20, 22, 29],
            [44, 49, 64],
            1,
            [138, 147, 166],
            2,
            [200, 206, 222],
            [154, 163, 181],
            RAMP_DARK_LABORATORY,
        ),
    },
    ColorScheme {
        id: "white_paper",
        name: "White Paper",
        dark: false,
        ui: ui_palette(
            [250, 250, 250],
            [240, 240, 242],
            [255, 255, 255],
            [232, 232, 236],
            [196, 196, 204],
            [28, 28, 34],
            [92, 92, 104],
            [31, 111, 235],
            [198, 40, 40],
            [176, 96, 0],
            4,
        ),
        math_color: [24, 24, 30, 255],
        plot: plot_palette(
            [255, 255, 255],
            [216, 220, 228],
            1,
            [48, 52, 60],
            2,
            [32, 36, 44],
            [64, 68, 76],
            RAMP_WHITE_PAPER,
        ),
    },
    ColorScheme {
        id: "high_contrast",
        name: "High Contrast",
        dark: true,
        ui: ui_palette(
            [0, 0, 0],
            [16, 16, 16],
            [0, 0, 0],
            [28, 28, 28],
            [255, 255, 255],
            [255, 255, 255],
            [224, 224, 224],
            [255, 230, 0],
            [255, 107, 107],
            [255, 176, 0],
            0,
        ),
        math_color: [255, 255, 255, 255],
        plot: plot_palette(
            [0, 0, 0],
            [102, 102, 102],
            1,
            [255, 255, 255],
            3,
            [255, 255, 255],
            [255, 255, 255],
            RAMP_HIGH_CONTRAST,
        ),
    },
    ColorScheme {
        id: "tokyo_night",
        name: "Tokyo Night",
        dark: true,
        ui: ui_palette(
            [26, 27, 38],
            [34, 36, 51],
            [22, 22, 30],
            [41, 46, 66],
            [59, 66, 97],
            [192, 202, 245],
            [137, 145, 184],
            [122, 162, 247],
            [247, 118, 142],
            [224, 175, 104],
            6,
        ),
        math_color: [192, 202, 245, 255],
        plot: plot_palette(
            [26, 27, 38],
            [47, 51, 77],
            1,
            [86, 95, 137],
            2,
            [192, 202, 245],
            [154, 165, 206],
            RAMP_TOKYO_NIGHT,
        ),
    },
    ColorScheme {
        id: "catppuccin_mocha",
        name: "Catppuccin Mocha",
        dark: true,
        ui: ui_palette(
            [30, 30, 46],
            [38, 39, 56],
            [24, 24, 37],
            [49, 50, 68],
            [69, 71, 90],
            [205, 214, 244],
            [166, 173, 200],
            [137, 180, 250],
            [243, 139, 168],
            [250, 179, 135],
            6,
        ),
        math_color: [205, 214, 244, 255],
        plot: plot_palette(
            [30, 30, 46],
            [49, 50, 68],
            1,
            [69, 71, 90],
            2,
            [205, 214, 244],
            [166, 173, 200],
            RAMP_CATPPUCCIN_MOCHA,
        ),
    },
    ColorScheme {
        id: "catppuccin_latte",
        name: "Catppuccin Latte",
        dark: false,
        ui: ui_palette(
            [239, 241, 245],
            [230, 233, 239],
            [255, 255, 255],
            [220, 224, 232],
            [188, 192, 204],
            [76, 79, 105],
            [108, 111, 133],
            [30, 102, 245],
            [210, 15, 57],
            [223, 142, 29],
            6,
        ),
        math_color: [76, 79, 105, 255],
        plot: plot_palette(
            [239, 241, 245],
            [220, 224, 232],
            1,
            [188, 192, 204],
            2,
            [76, 79, 105],
            [108, 111, 133],
            RAMP_CATPPUCCIN_LATTE,
        ),
    },
    ColorScheme {
        id: "nord",
        name: "Nord",
        dark: true,
        ui: ui_palette(
            [46, 52, 64],
            [51, 59, 74],
            [39, 44, 54],
            [59, 66, 82],
            [76, 86, 106],
            [236, 239, 244],
            [184, 192, 208],
            [136, 192, 208],
            [191, 97, 106],
            [235, 203, 139],
            6,
        ),
        math_color: [236, 239, 244, 255],
        plot: plot_palette(
            [46, 52, 64],
            [59, 66, 82],
            1,
            [76, 86, 106],
            2,
            [236, 239, 244],
            [216, 222, 233],
            RAMP_NORD,
        ),
    },
    ColorScheme {
        id: "gruvbox_dark",
        name: "Gruvbox Dark",
        dark: true,
        ui: ui_palette(
            [40, 40, 40],
            [50, 48, 47],
            [29, 32, 33],
            [60, 56, 54],
            [80, 73, 69],
            [235, 219, 178],
            [189, 174, 147],
            [250, 189, 47],
            [251, 73, 52],
            [254, 128, 25],
            4,
        ),
        math_color: [235, 219, 178, 255],
        plot: plot_palette(
            [40, 40, 40],
            [60, 56, 54],
            1,
            [102, 92, 84],
            2,
            [235, 219, 178],
            [189, 174, 147],
            RAMP_GRUVBOX_DARK,
        ),
    },
    ColorScheme {
        id: "solarized_light",
        name: "Solarized Light",
        dark: false,
        ui: ui_palette(
            [253, 246, 227],
            [245, 239, 220],
            [255, 251, 240],
            [238, 232, 213],
            [147, 161, 161],
            [88, 110, 117],
            [101, 123, 131],
            [38, 139, 210],
            [220, 50, 47],
            [181, 137, 0],
            4,
        ),
        math_color: [88, 110, 117, 255],
        plot: plot_palette(
            [253, 246, 227],
            [238, 232, 213],
            1,
            [147, 161, 161],
            2,
            [88, 110, 117],
            [101, 123, 131],
            RAMP_SOLARIZED_LIGHT,
        ),
    },
    ColorScheme {
        id: "dracula",
        name: "Dracula",
        dark: true,
        ui: ui_palette(
            [40, 42, 54],
            [48, 50, 65],
            [30, 31, 41],
            [56, 58, 74],
            [98, 114, 164],
            [248, 248, 242],
            [184, 184, 200],
            [189, 147, 249],
            [255, 85, 85],
            [255, 184, 108],
            6,
        ),
        math_color: [248, 248, 242, 255],
        plot: plot_palette(
            [40, 42, 54],
            [68, 71, 90],
            1,
            [98, 114, 164],
            2,
            [248, 248, 242],
            [191, 195, 217],
            RAMP_DRACULA,
        ),
    },
    ColorScheme {
        id: "one_dark",
        name: "One Dark",
        dark: true,
        ui: ui_palette(
            [40, 44, 52],
            [47, 52, 62],
            [33, 37, 43],
            [53, 59, 69],
            [75, 82, 99],
            [171, 178, 191],
            [130, 137, 151],
            [97, 175, 239],
            [224, 108, 117],
            [209, 154, 102],
            6,
        ),
        math_color: [171, 178, 191, 255],
        plot: plot_palette(
            [40, 44, 52],
            [59, 64, 72],
            1,
            [86, 92, 100],
            2,
            [171, 178, 191],
            [143, 150, 163],
            RAMP_ONE_DARK,
        ),
    },
    ColorScheme {
        id: "monokai",
        name: "Monokai",
        dark: true,
        ui: ui_palette(
            [39, 40, 34],
            [49, 50, 43],
            [30, 31, 28],
            [58, 59, 50],
            [117, 113, 94],
            [248, 248, 242],
            [197, 196, 184],
            [166, 226, 46],
            [249, 38, 114],
            [253, 151, 31],
            4,
        ),
        math_color: [248, 248, 242, 255],
        plot: plot_palette(
            [39, 40, 34],
            [62, 61, 50],
            1,
            [117, 113, 94],
            2,
            [248, 248, 242],
            [197, 196, 184],
            RAMP_MONOKAI,
        ),
    },
];

pub fn all_schemes() -> &'static [ColorScheme] {
    &SCHEMES
}

pub fn scheme_by_id(id: &str) -> ColorScheme {
    SCHEMES
        .iter()
        .copied()
        .find(|scheme| scheme.id == id)
        .unwrap_or_else(default_scheme)
}

pub fn default_scheme() -> ColorScheme {
    SCHEMES[0]
}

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

/// Blend a resting widget fill toward the accent by `strength` (0..=1).
fn feedback_tint(base: egui::Color32, accent: egui::Color32, strength: f32) -> egui::Color32 {
    let mix = |a: u8, b: u8| {
        (a as f32 * (1.0 - strength) + b as f32 * strength)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    egui::Color32::from_rgb(
        mix(base.r(), accent.r()),
        mix(base.g(), accent.g()),
        mix(base.b(), accent.b()),
    )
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
    let hover_fill = feedback_tint(widget_fill, accent, 0.18);
    let active_fill = feedback_tint(widget_fill, accent, 0.34);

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn linearize(channel: u8) -> f32 {
        let channel = channel as f32 / 255.0;
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    }

    fn luminance(color: [u8; 3]) -> f32 {
        0.2126 * linearize(color[0]) + 0.7152 * linearize(color[1]) + 0.0722 * linearize(color[2])
    }

    fn contrast(a: [u8; 3], b: [u8; 3]) -> f32 {
        let (la, lb) = (luminance(a), luminance(b));
        let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    fn contrast_color(color: egui::Color32, background: [u8; 3]) -> f32 {
        contrast([color.r(), color.g(), color.b()], background)
    }

    #[test]
    fn scheme_table_is_complete_unique_and_distinct() {
        let schemes = all_schemes();
        assert!(
            schemes.len() >= 9,
            "expected default, light, high-contrast and several themes, got {}",
            schemes.len()
        );

        let mut ids = HashSet::new();
        let mut names = HashSet::new();
        let mut ramps = HashSet::new();
        for scheme in schemes {
            assert!(!scheme.id.is_empty(), "scheme id must not be empty");
            assert!(!scheme.name.is_empty(), "scheme name must not be empty");
            assert!(ids.insert(scheme.id), "duplicate scheme id {}", scheme.id);
            assert!(
                names.insert(scheme.name),
                "duplicate scheme name {}",
                scheme.name
            );
            assert!(
                !scheme.plot.curve_ramp.is_empty() && scheme.plot.curve_ramp.len() <= 6,
                "scheme {} needs a 1..=6 color curve ramp",
                scheme.id
            );
            assert!(
                ramps.insert(scheme.plot.curve_ramp),
                "scheme {} repeats another scheme's plot ramp",
                scheme.id
            );
            assert!(scheme.plot.grid_width > 0, "grid width must be positive");
            assert!(scheme.plot.axes_width > 0, "axes width must be positive");
            assert_eq!(scheme.math_color[3], 255, "math color must be opaque");

            assert!(
                contrast(scheme.ui.text, scheme.ui.background) >= 4.5,
                "scheme {} text/background contrast is too low",
                scheme.id
            );
            assert!(
                contrast(scheme.math_color_to_rgb(), scheme.plot.background) >= 4.5,
                "scheme {} math foreground vs plot background is too low",
                scheme.id
            );
            assert!(
                contrast(scheme.plot.curve_ramp[0], scheme.plot.background) >= 1.5,
                "scheme {} curve color is too close to its plot background",
                scheme.id
            );
            for color in scheme.plot.curve_ramp {
                assert!(
                    *color != scheme.plot.background,
                    "scheme {} curve color equals plot background",
                    scheme.id
                );
            }
        }

        let default = default_scheme();
        assert_eq!(default.id, "dark_laboratory");
        assert_eq!(default.name, "Dark Laboratory");
        assert!(default.dark);

        assert_eq!(scheme_by_id("dark_laboratory").name, "Dark Laboratory");
        let white_paper = scheme_by_id("white_paper");
        assert_eq!(white_paper.name, "White Paper");
        assert!(!white_paper.dark);
        assert!(schemes.iter().any(|s| s.dark));
        assert!(schemes.iter().any(|s| !s.dark));

        let high_contrast = scheme_by_id("high_contrast");
        assert_eq!(high_contrast.name, "High Contrast");
        assert!(
            contrast(high_contrast.ui.text, high_contrast.ui.background) >= 15.0,
            "High Contrast should be very legible"
        );

        let themes = schemes
            .iter()
            .filter(|s| !matches!(s.id, "dark_laboratory" | "white_paper" | "high_contrast"))
            .count();
        assert!(themes >= 6, "expected several named themes, got {themes}");
    }

    trait SchemeExt {
        fn math_color_to_rgb(&self) -> [u8; 3];
    }

    impl SchemeExt for ColorScheme {
        fn math_color_to_rgb(&self) -> [u8; 3] {
            [self.math_color[0], self.math_color[1], self.math_color[2]]
        }
    }

    #[test]
    fn scheme_lookup_falls_back_to_default() {
        let default = default_scheme();
        assert_eq!(default.id, "dark_laboratory");
        assert_eq!(scheme_by_id("does_not_exist").id, default.id);
        assert_eq!(scheme_by_id("").id, default.id);
        assert_eq!(scheme_by_id("DARK_LABORATORY").id, default.id);

        for scheme in all_schemes() {
            let found = scheme_by_id(scheme.id);
            assert_eq!(found.id, scheme.id);
            assert_eq!(found.name, scheme.name);
        }
    }

    #[test]
    fn selection_text_color_picks_white_or_black_by_wcag_contrast() {
        assert_eq!(selection_text_color([0, 0, 0]), egui::Color32::WHITE);
        assert_eq!(selection_text_color([255, 255, 255]), egui::Color32::BLACK);
        assert_eq!(selection_text_color([10, 40, 120]), egui::Color32::WHITE);
        assert_eq!(selection_text_color([255, 240, 120]), egui::Color32::BLACK);

        for scheme in all_schemes() {
            for accent in [scheme.ui.accent, scheme.ui.selection] {
                let chosen = selection_text_color(accent);
                assert!(
                    chosen == egui::Color32::WHITE || chosen == egui::Color32::BLACK,
                    "selection text must be white or black"
                );
                assert!(
                    contrast_color(chosen, accent) >= 4.5,
                    "scheme {} selection text contrast on accent {accent:?} is {:.2}",
                    scheme.id,
                    contrast_color(chosen, accent)
                );
            }
        }

        // Sweep the RGB cube corners and midpoints for the 4.5:1 guarantee.
        for r in [0u8, 64, 128, 192, 255] {
            for g in [0u8, 64, 128, 192, 255] {
                for b in [0u8, 64, 128, 192, 255] {
                    let accent = [r, g, b];
                    assert!(
                        contrast_color(selection_text_color(accent), accent) >= 4.5,
                        "accent {accent:?} failed contrast"
                    );
                }
            }
        }
    }

    #[test]
    fn plot_style_and_math_style_follow_scheme() {
        for scheme in all_schemes() {
            let style = plot_style(scheme);
            assert_eq!(style.background, scheme.plot.background);
            assert_eq!(style.curve, scheme.plot.curve_ramp[0]);
            assert_eq!(style.axes, scheme.plot.axes);
            assert_eq!(style.axes_label, scheme.plot.axes_label);
            assert_eq!(style.tick_label, scheme.plot.tick_label);
            assert_eq!(style.grid, scheme.plot.grid);
            assert_eq!(style.grid_width, scheme.plot.grid_width);
            assert_eq!(style.axes_width, scheme.plot.axes_width);

            let json = serde_json::to_string(&style).unwrap();
            let parsed: PlotStyle = serde_json::from_str(&json).unwrap();
            assert_eq!(parsed, style);

            let math = math_style(scheme, 1.0);
            assert_eq!(math.font_size, 24);
            assert_eq!(math.color, scheme.math_color);
            assert_eq!(math.scale_percent, 100);
        }

        // HiDPI/fractional device pixel ratios scale the rasterization.
        assert_eq!(scale_percent_for_dpr(1.0), 100);
        assert_eq!(scale_percent_for_dpr(2.0), 200);
        assert_eq!(scale_percent_for_dpr(1.25), 125);
        assert_eq!(scale_percent_for_dpr(1.5), 150);
        assert_eq!(scale_percent_for_dpr(0.0), 100);
        assert_eq!(scale_percent_for_dpr(f32::NAN), 100);
        assert_eq!(math_style(&default_scheme(), 2.0).scale_percent, 200);

        // Light and dark schemes really produce different math foregrounds.
        let dark_math = math_style(&scheme_by_id("dark_laboratory"), 1.0);
        let light_math = math_style(&scheme_by_id("white_paper"), 1.0);
        assert_ne!(dark_math.color, light_math.color);
        assert!(dark_math.color[0] > 200 && dark_math.color[1] > 200);
        assert!(light_math.color[0] < 80 && light_math.color[1] < 80);
    }

    #[test]
    fn status_colors_follow_scheme_and_keep_contrast() {
        let dark = status_colors(&scheme_by_id("dark_laboratory"));
        let light = status_colors(&scheme_by_id("white_paper"));
        assert_ne!(dark.success, light.success);
        assert_ne!(dark.plot, light.plot);

        for scheme in all_schemes() {
            let colors = status_colors(scheme);
            let background = scheme.ui.background;
            let checks = [
                ("pending", colors.pending, 4.5),
                ("success", colors.success, 4.5),
                ("plot", colors.plot, 4.5),
                ("error", colors.error, 4.5),
                ("cancelled", colors.cancelled, 3.0),
            ];
            for (name, color, minimum) in checks {
                let ratio = contrast_color(color, background);
                assert!(
                    ratio >= minimum - 0.01,
                    "scheme {} status dot {name} contrast {ratio:.2} < {minimum}",
                    scheme.id
                );
            }
            assert_ne!(colors.success, colors.plot);
        }
    }

    #[test]
    fn apply_visuals_themes_context_and_is_idempotent() {
        let ctx = egui::Context::default();

        let dark = scheme_by_id("dark_laboratory");
        apply_visuals(&ctx, &dark);
        let first = ctx.global_style().visuals.clone();
        apply_visuals(&ctx, &dark);
        let second = ctx.global_style().visuals.clone();
        assert_eq!(first, second, "apply_visuals must be idempotent");

        assert_eq!(ctx.theme(), egui::Theme::Dark);
        assert!(second.dark_mode);
        assert_eq!(second.panel_fill, color32(dark.ui.background));
        assert_eq!(second.window_fill, color32(dark.ui.background));
        assert_eq!(second.selection.bg_fill, color32(dark.ui.selection));
        assert_eq!(
            second.selection.stroke.color,
            selection_text_color(dark.ui.selection)
        );
        assert_eq!(second.hyperlink_color, color32(dark.ui.accent));
        assert_eq!(second.error_fg_color, color32(dark.ui.error));
        assert_eq!(second.warn_fg_color, color32(dark.ui.warning));
        assert_eq!(second.weak_text_color(), color32(dark.ui.weak_text));
        assert_eq!(
            second.widgets.inactive.corner_radius,
            egui::CornerRadius::same(dark.ui.rounding)
        );

        let light = scheme_by_id("white_paper");
        apply_visuals(&ctx, &light);
        let style = ctx.global_style().visuals.clone();
        apply_visuals(&ctx, &light);
        assert_eq!(style, ctx.global_style().visuals.clone());
        assert_eq!(ctx.theme(), egui::Theme::Light);
        assert!(!style.dark_mode);
        assert_eq!(style.panel_fill, color32(light.ui.background));
        assert_eq!(
            style.selection.stroke.color,
            selection_text_color(light.ui.selection)
        );
        assert_eq!(style.text_color(), color32(light.ui.text));
        assert_eq!(style.weak_text_color(), color32(light.ui.weak_text));

        // Both stored themes are configured so a later switch has no stale colors.
        let dark_style = ctx.style_of(egui::Theme::Dark);
        assert_eq!(dark_style.visuals.panel_fill, color32(light.ui.background));
        assert_eq!(
            ctx.global_style().spacing.item_spacing,
            egui::vec2(8.0, 4.0)
        );
    }
}
