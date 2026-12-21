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
fn oversized_formula_fails_cleanly_instead_of_exceeding_texture_limit() {
    let long = format!("\\mathrm{{{}}}", "m".repeat(2000));
    let err = rasterize_latex(&long, &MathStyle::default()).unwrap_err();
    assert!(err.contains("too large"), "{err}");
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

fn wait_failed(renderer: &mut MathRenderer, ctx: &egui::Context, latex: &str, style: &MathStyle) {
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
