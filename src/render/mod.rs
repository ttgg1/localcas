use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;

use ratex_layout::{layout, to_display_list, validate_layout, LayoutOptions};
use ratex_parser::parser::parse;
use ratex_render::{render_to_png, RenderOptions};
use ratex_types::color::Color;
use ratex_types::math_style::MathStyle as TexMathStyle;

/// Padding around the rendered formula, in CSS pixels before scaling.
const FORMULA_PADDING: f32 = 4.0;

/// Default maximum number of cached math textures (ready or failed).
pub const MAX_MATH_TEXTURES: usize = 128;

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
    Ok(MathImage {
        width: decoded.width,
        height: decoded.height,
        rgba: decoded.rgba,
    })
}

type MathKey = (String, MathStyle);

struct CacheSlot {
    value: CacheValue,
    last_used: u64,
}

enum CacheValue {
    Ready(egui::TextureHandle),
    Failed,
}

struct RasterJob {
    generation: u64,
    key: MathKey,
    latex: String,
    style: MathStyle,
}

struct RasterResult {
    generation: u64,
    key: MathKey,
    result: Result<MathImage, String>,
}

/// State of a formula texture in the asynchronous renderer.
#[derive(Clone)]
pub enum MathTextureState {
    Ready(egui::TextureHandle),
    Pending,
    Failed,
}

/// Async typesetting pipeline: the UI requests `(latex, style)` keys, a
/// worker thread parses/lays out/rasterizes RaTeX off the UI thread, and poll
/// results are uploaded as egui textures on the UI thread. Ready/failed
/// entries are cached in a bounded LRU keyed by `(latex, style)`.
pub struct MathRenderer {
    cache: HashMap<MathKey, CacheSlot>,
    tick: u64,
    capacity: usize,
    in_flight: HashSet<MathKey>,
    generation: u64,
    active_generation: Arc<AtomicU64>,
    jobs: Option<Sender<RasterJob>>,
    results: Receiver<RasterResult>,
    worker: Option<JoinHandle<()>>,
}

impl MathRenderer {
    pub fn new(ctx: &egui::Context) -> Self {
        Self::with_capacity(ctx, MAX_MATH_TEXTURES)
    }

    /// Construct a renderer with an explicit LRU capacity (used by tests and
    /// for bounding memory in small environments).
    pub fn with_capacity(ctx: &egui::Context, capacity: usize) -> Self {
        let (job_tx, job_rx) = mpsc::channel::<RasterJob>();
        let (result_tx, result_rx) = mpsc::channel::<RasterResult>();
        let active_generation = Arc::new(AtomicU64::new(0));
        let worker_generation = Arc::clone(&active_generation);
        let repaint_ctx = ctx.clone();
        let worker = std::thread::Builder::new()
            .name("localcas-math-raster".to_string())
            .spawn(move || {
                while let Ok(job) = job_rx.recv() {
                    if job.generation != worker_generation.load(Ordering::Relaxed) {
                        continue;
                    }
                    let result = rasterize_latex(&job.latex, &job.style);
                    if result_tx
                        .send(RasterResult {
                            generation: job.generation,
                            key: job.key,
                            result,
                        })
                        .is_err()
                    {
                        break;
                    }
                    repaint_ctx.request_repaint();
                }
            })
            .expect("failed to spawn math raster worker thread");
        Self {
            cache: HashMap::new(),
            tick: 0,
            capacity: capacity.max(1),
            in_flight: HashSet::new(),
            generation: 0,
            active_generation,
            jobs: Some(job_tx),
            results: result_rx,
            worker: Some(worker),
        }
    }

    /// Invalidate all cached textures and in-flight work when the scheme
    /// changes; results from older generations are discarded.
    pub fn set_generation(&mut self, generation: u64) {
        if generation != self.generation {
            self.generation = generation;
            self.active_generation.store(generation, Ordering::Relaxed);
            self.cache.clear();
            self.in_flight.clear();
        }
    }

    /// Replace the current generation with a fresh one, invalidating caches.
    pub fn clear(&mut self) {
        let next = self.generation.wrapping_add(1);
        self.set_generation(next);
    }

    /// Poll completed worker results, uploading accepted textures onto the UI
    /// thread. Returns `true` when a texture or failure was applied.
    pub fn poll(&mut self, ctx: &egui::Context) -> bool {
        let mut changed = false;
        while let Ok(result) = self.results.try_recv() {
            if result.generation == self.generation {
                self.in_flight.remove(&result.key);
            }
            if self.process_result(ctx, result) {
                changed = true;
            }
        }
        changed
    }

    fn process_result(&mut self, ctx: &egui::Context, result: RasterResult) -> bool {
        if result.generation != self.generation {
            return false;
        }
        match result.result {
            Ok(image) => {
                let color_image = egui::ColorImage::from_rgba_unmultiplied(
                    [image.width as usize, image.height as usize],
                    &image.rgba,
                );
                let handle = ctx.load_texture(
                    format!("ratex-math-{}x{}", image.width, image.height),
                    color_image,
                    egui::TextureOptions::LINEAR,
                );
                self.insert(result.key, CacheValue::Ready(handle));
                true
            }
            Err(_) => {
                self.insert(result.key, CacheValue::Failed);
                true
            }
        }
    }

    fn insert(&mut self, key: MathKey, value: CacheValue) {
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        self.cache.insert(
            key,
            CacheSlot {
                value,
                last_used: tick,
            },
        );
        while self.cache.len() > self.capacity {
            let Some(oldest) = self
                .cache
                .iter()
                .min_by_key(|(_, slot)| slot.last_used)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            self.cache.remove(&oldest);
        }
    }

    /// Look up a cached texture or enqueue background rasterization.
    ///
    /// Returns [`MathTextureState::Pending`] while the worker is typesetting;
    /// callers should show a subtle placeholder and poll next frame.
    pub fn request(&mut self, latex: &str, style: &MathStyle) -> MathTextureState {
        let key = (latex.to_string(), style.clone());
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        if let Some(slot) = self.cache.get_mut(&key) {
            slot.last_used = tick;
            return match &slot.value {
                CacheValue::Ready(handle) => MathTextureState::Ready(handle.clone()),
                CacheValue::Failed => MathTextureState::Failed,
            };
        }
        if self.in_flight.contains(&key) {
            return MathTextureState::Pending;
        }
        let job = RasterJob {
            generation: self.generation,
            key: key.clone(),
            latex: latex.to_string(),
            style: style.clone(),
        };
        let sent = self
            .jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send(job).is_ok());
        if sent {
            self.in_flight.insert(key);
            MathTextureState::Pending
        } else {
            MathTextureState::Failed
        }
    }
}

impl Drop for MathRenderer {
    fn drop(&mut self) {
        self.jobs.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Logical display size for a rasterized formula texture.
///
/// RaTeX textures are rendered at `scale_percent` percent of logical pixels
/// (the device pixel ratio), so divide the pixel size by that scale before
/// fitting to `max_width`/`max_height` points.
pub fn display_size(
    pixel_size: egui::Vec2,
    scale_percent: u32,
    max_width: f32,
    max_height: f32,
) -> egui::Vec2 {
    let scale = scale_percent.clamp(1, 1600) as f32 / 100.0;
    let natural = egui::vec2(pixel_size.x / scale, pixel_size.y / scale);
    if natural.x <= 0.0 || natural.y <= 0.0 {
        return natural;
    }
    let max_width = max_width.max(1.0);
    let mut factor = 1.0_f32;
    if natural.x > max_width {
        factor = factor.min(max_width / natural.x);
    }
    if max_height.is_finite() && max_height > 0.0 && natural.y > max_height {
        factor = factor.min(max_height / natural.y);
    }
    natural * factor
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
    fn rasterizes_pmatrix_vectors_and_operations() {
        for latex in [
            r"\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}",
            r"\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix} \times \begin{pmatrix} x \\ y \\ z \end{pmatrix}",
            r"\begin{pmatrix} 0 \\ 0 \\ 0 \end{pmatrix}",
        ] {
            let img = rasterize_latex(latex, &MathStyle::default()).unwrap();
            assert!(img.width > 0 && img.height > 0, "{latex}");
            assert_eq!(img.rgba.len(), (img.width * img.height * 4) as usize);
            assert!(
                img.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0),
                "{latex}"
            );
        }
    }

    #[test]
    fn rasterizes_pmatrix_matrices_and_matrix_results() {
        for latex in [
            r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}",
            r"\begin{pmatrix} -2 & 1 \\ \frac{3}{2} & -\frac{1}{2} \end{pmatrix}",
            r"\begin{pmatrix} x & y \\ 1 & \phi \end{pmatrix}",
            r"\left\{1, 3\right\}",
            r"\left\{ \lambda = 1:\ \left[\begin{pmatrix} 1 \\ 1 \end{pmatrix}\right];\ \lambda = 3:\ \left[\begin{pmatrix} 1 \\ -1 \end{pmatrix}\right] \right\}",
            r"\left\{ \lambda = 2:\ \left[\begin{pmatrix} 1 \\ 0 \end{pmatrix}\right]\ (\text{algebraic multiplicity } 2) \right\}",
            r"x = 2,\ y = 1",
        ] {
            let img = rasterize_latex(latex, &MathStyle::default()).unwrap();
            assert!(img.width > 0 && img.height > 0, "{latex}");
            assert_eq!(img.rgba.len(), (img.width * img.height * 4) as usize);
            assert!(
                img.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0),
                "{latex}"
            );
        }
    }

    use std::time::{Duration, Instant};

    fn wait_ready(
        renderer: &mut MathRenderer,
        ctx: &egui::Context,
        latex: &str,
        style: &MathStyle,
    ) -> egui::TextureHandle {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            renderer.poll(ctx);
            match renderer.request(latex, style) {
                MathTextureState::Ready(texture) => return texture,
                MathTextureState::Pending => {
                    assert!(
                        Instant::now() < deadline,
                        "timed out waiting for texture {latex:?}"
                    );
                    std::thread::sleep(Duration::from_millis(5));
                }
                MathTextureState::Failed => {
                    panic!("unexpected failure rasterizing {latex:?}")
                }
            }
        }
    }

    fn wait_failed(
        renderer: &mut MathRenderer,
        ctx: &egui::Context,
        latex: &str,
        style: &MathStyle,
    ) {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            renderer.poll(ctx);
            match renderer.request(latex, style) {
                MathTextureState::Failed => return,
                MathTextureState::Pending => {
                    assert!(
                        Instant::now() < deadline,
                        "timed out waiting for failure {latex:?}"
                    );
                    std::thread::sleep(Duration::from_millis(5));
                }
                MathTextureState::Ready(_) => panic!("expected {latex:?} to fail"),
            }
        }
    }

    #[test]
    fn async_renderer_caches_by_latex_and_style_and_handles_invalid() {
        let ctx = egui::Context::default();
        let mut renderer = MathRenderer::new(&ctx);
        renderer.set_generation(1);
        let style = MathStyle::default();

        assert!(
            matches!(
                renderer.request(r"\int x^{2}\,dx", &style),
                MathTextureState::Pending
            ),
            "first request must be async (pending), not a blocking UI render"
        );
        let first = wait_ready(&mut renderer, &ctx, r"\int x^{2}\,dx", &style);
        match renderer.request(r"\int x^{2}\,dx", &style) {
            MathTextureState::Ready(cached) => assert_eq!(first.id(), cached.id()),
            _ => panic!("expected cached texture"),
        }

        assert!(matches!(
            renderer.request(r"\frac{", &style),
            MathTextureState::Pending
        ));
        wait_failed(&mut renderer, &ctx, r"\frac{", &style);
        assert!(
            matches!(
                renderer.request(r"\frac{", &style),
                MathTextureState::Failed
            ),
            "failed LaTeX is negatively cached"
        );

        let other_latex = wait_ready(&mut renderer, &ctx, r"\frac{1}{2}", &style);
        assert_ne!(first.id(), other_latex.id());

        let scaled_style = MathStyle {
            scale_percent: 200,
            ..style.clone()
        };
        assert!(matches!(
            renderer.request(r"\int x^{2}\,dx", &scaled_style),
            MathTextureState::Pending
        ));
        let other_style = wait_ready(&mut renderer, &ctx, r"\int x^{2}\,dx", &scaled_style);
        assert_ne!(first.id(), other_style.id());

        renderer.clear();
        assert!(
            matches!(
                renderer.request(r"\int x^{2}\,dx", &style),
                MathTextureState::Pending
            ),
            "clear must invalidate cached textures"
        );
        let after_clear = wait_ready(&mut renderer, &ctx, r"\int x^{2}\,dx", &style);
        assert_ne!(first.id(), after_clear.id());
    }

    #[test]
    fn renderer_cache_is_bounded_lru() {
        let ctx = egui::Context::default();
        let mut renderer = MathRenderer::with_capacity(&ctx, 2);
        renderer.set_generation(1);
        let style = MathStyle::default();

        let a = wait_ready(&mut renderer, &ctx, "a", &style);
        let b = wait_ready(&mut renderer, &ctx, "b", &style);
        let a_again = wait_ready(&mut renderer, &ctx, "a", &style);
        assert_eq!(a.id(), a_again.id());
        let c = wait_ready(&mut renderer, &ctx, "c", &style);
        assert_eq!(renderer.cache.len(), 2, "cache must stay bounded");

        assert!(
            matches!(renderer.request("a", &style), MathTextureState::Ready(_)),
            "recently used entry stays cached"
        );
        assert!(
            matches!(renderer.request("b", &style), MathTextureState::Pending),
            "least recently used entry is evicted"
        );
        assert!(matches!(
            renderer.request("c", &style),
            MathTextureState::Ready(_)
        ));

        let b_new = wait_ready(&mut renderer, &ctx, "b", &style);
        assert_ne!(b.id(), b_new.id());
        assert_eq!(renderer.cache.len(), 2);
        assert_ne!(c.id(), b_new.id());
    }

    #[test]
    fn stale_generation_results_are_discarded_on_scheme_change() {
        let ctx = egui::Context::default();
        let mut renderer = MathRenderer::with_capacity(&ctx, 4);
        renderer.set_generation(1);
        let style = MathStyle::default();
        let key = ("x".to_string(), style.clone());

        // A result produced for generation 1 arriving after generation 2 is stale.
        renderer.set_generation(2);
        renderer.process_result(
            &ctx,
            RasterResult {
                generation: 1,
                key: key.clone(),
                result: Ok(MathImage {
                    width: 1,
                    height: 1,
                    rgba: vec![0, 0, 0, 0],
                }),
            },
        );
        assert!(
            renderer.cache.is_empty(),
            "stale generation result must be discarded"
        );

        renderer.process_result(
            &ctx,
            RasterResult {
                generation: 2,
                key: key.clone(),
                result: Ok(MathImage {
                    width: 1,
                    height: 1,
                    rgba: vec![255, 0, 0, 255],
                }),
            },
        );
        assert_eq!(renderer.cache.len(), 1);
        assert!(matches!(
            renderer.request("x", &style),
            MathTextureState::Ready(_)
        ));

        // Switching generation while a request is in flight clears the old
        // generation and never populates the new cache with the stale result.
        assert!(matches!(
            renderer.request("late", &style),
            MathTextureState::Pending
        ));
        renderer.set_generation(3);
        std::thread::sleep(Duration::from_millis(100));
        renderer.poll(&ctx);
        assert!(renderer.cache.is_empty());
    }

    #[test]
    fn display_size_accounts_for_device_pixel_ratio_and_bounds() {
        let dpr2 = display_size(egui::vec2(200.0, 100.0), 200, 1000.0, f32::INFINITY);
        assert!((dpr2.x - 100.0).abs() < 1e-3);
        assert!((dpr2.y - 50.0).abs() < 1e-3);

        let fractional = display_size(egui::vec2(250.0, 125.0), 125, 1000.0, f32::INFINITY);
        assert!((fractional.x - 200.0).abs() < 1e-3);
        assert!((fractional.y - 100.0).abs() < 1e-3);

        let width_limited = display_size(egui::vec2(200.0, 100.0), 200, 80.0, f32::INFINITY);
        assert!((width_limited.x - 80.0).abs() < 1e-3);
        assert!((width_limited.y - 40.0).abs() < 1e-3);

        let height_limited = display_size(egui::vec2(200.0, 100.0), 100, 1000.0, 50.0);
        assert!((height_limited.x - 100.0).abs() < 1e-3);
        assert!((height_limited.y - 50.0).abs() < 1e-3);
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
