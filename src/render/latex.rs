use ratex_layout::{layout, to_display_list, validate_layout, LayoutOptions};
use ratex_parser::parser::parse;
use ratex_render::{render_to_png, RenderOptions};
use ratex_types::color::Color;
use ratex_types::math_style::MathStyle as TexMathStyle;

use super::png::decode_png_bytes;

/// Padding around the rendered formula, in CSS pixels before scaling.
const FORMULA_PADDING: f32 = 4.0;

/// Conservative upper bound for a rasterized formula texture side. Longer
/// formulas fail cleanly instead of panicking when uploaded as a GPU texture.
pub const MAX_MATH_TEXTURE_SIDE: u32 = 2048;

/// Visual style for a rasterized math formula.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MathStyle {
    pub font_size: u32,
    pub color: [u8; 4],
    pub scale_percent: u32,
}

impl Default for MathStyle {
    fn default() -> Self {
        Self {
            font_size: 24,
            color: [235, 235, 235, 255],
            scale_percent: 100,
        }
    }
}

/// Straight-alpha RGBA pixels produced by rasterizing a formula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MathImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Validate that `latex` can be parsed and laid out by RaTeX without
/// rasterizing it. Used for live formula validation and friendly errors.
pub fn validate_latex(latex: &str) -> Result<(), String> {
    let latex = latex.trim();
    if latex.is_empty() {
        return Err("empty LaTeX formula".to_string());
    }
    let ast = parse(latex).map_err(|err| format!("LaTeX parse error: {err}"))?;
    let layout_options = LayoutOptions::default()
        .with_style(TexMathStyle::Display)
        .with_color(Color::new(1.0, 1.0, 1.0, 1.0));
    let layout_box = layout(&ast, &layout_options);
    validate_layout(&layout_box).map_err(|err| format!("LaTeX layout error: {err}"))
}

/// Rasterize `latex` with the embedded KaTeX fonts.
///
/// Mapping from [`MathStyle`] to RaTeX options:
/// - `font_size` is the RaTeX base font size in pixels (clamped to at least 1).
/// - `color` supplies the glyph color as straight RGBA; the background is
///   transparent so callers can draw the texture over their own surface.
/// - `scale_percent` becomes RaTeX's `device_pixel_ratio` (clamped to 1..=1600
///   percent, since RaTeX accepts ratios up to 16).
///
/// Invalid or empty LaTeX returns `Err` instead of panicking.
pub fn rasterize_latex(latex: &str, style: &MathStyle) -> Result<MathImage, String> {
    let latex = latex.trim();
    if latex.is_empty() {
        return Err("empty LaTeX formula".to_string());
    }

    let ast = parse(latex).map_err(|err| format!("LaTeX parse error: {err}"))?;
    let layout_options = LayoutOptions::default()
        .with_style(TexMathStyle::Display)
        .with_color(Color::new(
            style.color[0] as f32 / 255.0,
            style.color[1] as f32 / 255.0,
            style.color[2] as f32 / 255.0,
            style.color[3] as f32 / 255.0,
        ));
    let layout_box = layout(&ast, &layout_options);
    validate_layout(&layout_box)?;
    let display_list = to_display_list(&layout_box);

    let render_options = RenderOptions {
        font_size: style.font_size.max(1) as f32,
        padding: FORMULA_PADDING,
        background_color: Color::new(0.0, 0.0, 0.0, 0.0),
        font_dir: String::new(),
        device_pixel_ratio: (style.scale_percent.clamp(1, 1600) as f32) / 100.0,
    };
    let png = render_to_png(&display_list, &render_options)?;
    let decoded = decode_png_bytes(&png)?;
    if decoded.width > MAX_MATH_TEXTURE_SIDE || decoded.height > MAX_MATH_TEXTURE_SIDE {
        return Err(format!(
            "rendered formula is too large ({}x{})",
            decoded.width, decoded.height
        ));
    }
    Ok(MathImage {
        width: decoded.width,
        height: decoded.height,
        rgba: decoded.rgba,
    })
}
