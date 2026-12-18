use std::collections::HashMap;
use std::path::Path;

use ratex_layout::{layout, to_display_list, validate_layout, LayoutOptions};
use ratex_parser::parser::parse;
use ratex_render::{render_to_png, RenderOptions};
use ratex_types::color::Color;
use ratex_types::math_style::MathStyle as TexMathStyle;

/// Padding around the rendered formula, in CSS pixels before scaling.
const FORMULA_PADDING: f32 = 4.0;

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
    Ok(MathImage {
        width: decoded.width,
        height: decoded.height,
        rgba: decoded.rgba,
    })
}

/// Cache of math textures keyed by `(latex, style)`.
#[derive(Default)]
pub struct MathRenderer {
    cache: HashMap<(String, MathStyle), egui::TextureHandle>,
}

impl MathRenderer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Return a texture for `latex`, rendering and caching it on first use.
    ///
    /// Returns `None` when the LaTeX cannot be rasterized so callers can fall
    /// back to plain text.
    pub fn texture(
        &mut self,
        ctx: &egui::Context,
        latex: &str,
        style: &MathStyle,
    ) -> Option<egui::TextureHandle> {
        let key = (latex.to_string(), style.clone());
        if let Some(handle) = self.cache.get(&key) {
            return Some(handle.clone());
        }

        let image = rasterize_latex(latex, style).ok()?;
        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [image.width as usize, image.height as usize],
            &image.rgba,
        );
        let handle = ctx.load_texture(
            format!("ratex-math-{}x{}", image.width, image.height),
            color_image,
            egui::TextureOptions::LINEAR,
        );
        self.cache.insert(key, handle.clone());
        Some(handle)
    }

    pub fn clear(&mut self) {
        self.cache.clear();
    }
}

/// Straight-alpha RGBA pixels decoded from a PNG file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Decode a PNG file to straight-alpha RGBA pixels.
///
/// Missing, unreadable, or malformed files return `Err` instead of panicking.
pub fn decode_png(path: &Path) -> Result<DecodedImage, String> {
    let bytes = std::fs::read(path).map_err(|err| format!("failed to read PNG: {err}"))?;
    decode_png_bytes(&bytes)
}

/// Composite straight-alpha RGBA pixels over an opaque background color,
/// returning opaque RGBA pixels.
pub fn composite_over_background(decoded: &DecodedImage, background: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::with_capacity(decoded.rgba.len());
    for pixel in decoded.rgba.as_chunks::<4>().0 {
        let alpha = pixel[3] as u32;
        let inv = 255 - alpha;
        for channel in 0..3 {
            let blended =
                (pixel[channel] as u32 * alpha + background[channel] as u32 * inv + 127) / 255;
            out.push(blended as u8);
        }
        out.push(255);
    }
    out
}

/// Decode a PNG file and composite any transparency onto `background`.
pub fn decode_png_on_background(path: &Path, background: [u8; 3]) -> Result<DecodedImage, String> {
    let decoded = decode_png(path)?;
    Ok(DecodedImage {
        width: decoded.width,
        height: decoded.height,
        rgba: composite_over_background(&decoded, background),
    })
}

fn decode_png_bytes(bytes: &[u8]) -> Result<DecodedImage, String> {
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|err| format!("failed to decode PNG: {err}"))?;
    let rgba = image.to_rgba8();
    Ok(DecodedImage {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rasterizes_valid_latex_to_rgba() {
        let img = rasterize_latex(r"\int x^{2}\,dx", &MathStyle::default()).unwrap();
        assert!(img.width > 0 && img.height > 0);
        assert_eq!(img.rgba.len(), (img.width * img.height * 4) as usize);
        assert!(img.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
    }

    #[test]
    fn invalid_latex_and_bad_png_are_errors() {
        assert!(rasterize_latex(r"\frac{", &MathStyle::default()).is_err());
        assert!(decode_png(std::path::Path::new("/nonexistent/plot.png")).is_err());
    }

    #[test]
    fn texture_caches_by_latex_and_style() {
        let ctx = egui::Context::default();
        let mut renderer = MathRenderer::new();
        let style = MathStyle::default();

        let first = renderer
            .texture(&ctx, r"\int x^{2}\,dx", &style)
            .expect("valid LaTeX should produce a texture");
        let cached = renderer
            .texture(&ctx, r"\int x^{2}\,dx", &style)
            .expect("cached LaTeX should produce a texture");
        assert_eq!(first.id(), cached.id());
        assert!(renderer.texture(&ctx, r"\frac{", &style).is_none());

        let other_latex = renderer
            .texture(&ctx, r"\frac{1}{2}", &style)
            .expect("valid LaTeX should produce a texture");
        assert_ne!(first.id(), other_latex.id());

        let scaled_style = MathStyle {
            scale_percent: 200,
            ..style.clone()
        };
        let other_style = renderer
            .texture(&ctx, r"\int x^{2}\,dx", &scaled_style)
            .expect("valid LaTeX should produce a texture");
        assert_ne!(first.id(), other_style.id());

        renderer.clear();
        let after_clear = renderer
            .texture(&ctx, r"\int x^{2}\,dx", &style)
            .expect("valid LaTeX should produce a texture after clear");
        assert_ne!(first.id(), after_clear.id());
    }

    #[test]
    fn default_style_matches_brief() {
        let style = MathStyle::default();
        assert_eq!(style.font_size, 24);
        assert_eq!(style.color, [235, 235, 235, 255]);
        assert_eq!(style.scale_percent, 100);
    }

    #[test]
    fn style_color_font_size_and_scale_are_honored() {
        let base_style = MathStyle::default();
        let base = rasterize_latex(r"\int x^{2}\,dx", &base_style).unwrap();

        let red_style = MathStyle {
            color: [255, 0, 0, 255],
            ..base_style.clone()
        };
        let red = rasterize_latex(r"\int x^{2}\,dx", &red_style).unwrap();
        assert!(
            red.rgba
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[3] > 0 && p[0] > 0 && p[1] == 0 && p[2] == 0),
            "expected opaque red pixels"
        );

        let larger_font_style = MathStyle {
            font_size: 48,
            ..base_style.clone()
        };
        let larger_font = rasterize_latex(r"\int x^{2}\,dx", &larger_font_style).unwrap();
        assert!(larger_font.width > base.width);
        assert!(larger_font.height > base.height);

        let scaled_style = MathStyle {
            scale_percent: 200,
            ..base_style
        };
        let scaled = rasterize_latex(r"\int x^{2}\,dx", &scaled_style).unwrap();
        assert!(scaled.width > base.width);
        assert!(scaled.height > base.height);
    }

    #[test]
    fn composite_over_background_blends_transparent_pixels() {
        let decoded = DecodedImage {
            width: 3,
            height: 1,
            rgba: vec![255, 0, 0, 255, 0, 255, 0, 128, 10, 20, 30, 0],
        };
        let composited = composite_over_background(&decoded, [100, 110, 120]);
        assert_eq!(
            composited,
            vec![
                255, 0, 0, 255, // opaque stays exact
                50, 183, 60, 255, // half green over background
                100, 110, 120, 255, // fully transparent becomes background
            ]
        );
    }

    #[test]
    fn decode_png_reads_rgba_pixels_and_rejects_invalid_files() {
        let dir = std::env::temp_dir().join(format!(
            "localcas-render-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();

        let png_path = dir.join("pixels.png");
        let rgba = vec![255, 0, 0, 255, 0, 255, 0, 128];
        image::save_buffer_with_format(
            &png_path,
            &rgba,
            2,
            1,
            image::ColorType::Rgba8,
            image::ImageFormat::Png,
        )
        .unwrap();

        let decoded = decode_png(&png_path).unwrap();
        assert_eq!(decoded.width, 2);
        assert_eq!(decoded.height, 1);
        assert_eq!(decoded.rgba, rgba);

        let invalid_path = dir.join("invalid.png");
        std::fs::write(&invalid_path, b"not a png").unwrap();
        assert!(decode_png(&invalid_path).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
