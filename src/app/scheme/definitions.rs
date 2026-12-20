use serde::{Deserialize, Serialize};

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
