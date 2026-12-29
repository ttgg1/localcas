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
fn semantic_foregrounds_and_quick_fix_surfaces_meet_wcag_aa() {
    let ctx = egui::Context::default();
    let rgb = |color: egui::Color32| [color.r(), color.g(), color.b()];

    for scheme in all_schemes() {
        apply_visuals(&ctx, scheme);
        let visuals = ctx.global_style().visuals.clone();
        let ui = &scheme.ui;

        let weak = visuals.weak_text_color();
        let error = visuals.error_fg_color;
        let warning = visuals.warn_fg_color;
        let accent = visuals.hyperlink_color;
        let widget_fill = visuals.widgets.inactive.bg_fill;
        let hover_fill = visuals.widgets.hovered.bg_fill;
        let active_fill = visuals.widgets.active.bg_fill;
        let selection_fill = visuals.selection.bg_fill;

        // Palette-only corrections stay visible through the existing mappings.
        assert_eq!(weak, color32(ui.weak_text));
        assert_eq!(error, color32(ui.error));
        assert_eq!(warning, color32(ui.warning));
        assert_eq!(accent, color32(ui.accent));
        assert_eq!(selection_fill, color32(ui.selection));
        assert_eq!(ui.selection, ui.accent);
        assert_eq!(widget_fill, color32(ui.widget_fill));

        let pairs = [
            ("weak_text", weak, ui.background, "background"),
            ("weak_text", weak, ui.surface, "surface"),
            ("weak_text", weak, ui.input_bg, "input_bg"),
            ("error", error, ui.background, "background"),
            ("error", error, ui.surface, "surface"),
            ("error", error, ui.input_bg, "input_bg"),
            ("warning", warning, ui.background, "background"),
            ("warning", warning, ui.surface, "surface"),
            ("accent", accent, ui.background, "background"),
            ("accent", accent, ui.surface, "surface"),
            ("accent", accent, rgb(widget_fill), "resting widget fill"),
            ("accent", accent, rgb(hover_fill), "hovered widget fill"),
            ("accent", accent, rgb(active_fill), "active widget fill"),
        ];
        for (label, foreground, background, surface) in pairs {
            let ratio = contrast_color(foreground, background);
            assert!(
                ratio >= 4.5,
                "scheme {} {label} on {surface} contrast {ratio:.2} < 4.5",
                scheme.id
            );
        }

        assert_eq!(
            visuals.selection.stroke.color,
            selection_text_color(ui.selection)
        );
        assert!(
            contrast_color(visuals.selection.stroke.color, rgb(selection_fill)) >= 4.5,
            "scheme {} selection text contrast is too low",
            scheme.id
        );

        // Quick-fix fills keep hover/active states distinct from resting,
        // each other, and the accent selection fill.
        assert_ne!(hover_fill, widget_fill, "scheme {}", scheme.id);
        assert_ne!(active_fill, widget_fill, "scheme {}", scheme.id);
        assert_ne!(hover_fill, active_fill, "scheme {}", scheme.id);
        assert_ne!(selection_fill, widget_fill, "scheme {}", scheme.id);
        assert_ne!(selection_fill, hover_fill, "scheme {}", scheme.id);
        assert_ne!(selection_fill, active_fill, "scheme {}", scheme.id);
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
