use crate::support::*;
use localcas::app::scheme::{plot_style, scheme_by_id};
use localcas::render::decode_png;
use localcas::sage::protocol::{EvalKind, Request};

#[test]
fn styled_plots_follow_requested_plot_style_and_legacy_default_works() {
    let mut worker = Worker::spawn();
    let dark = plot_style(&scheme_by_id("dark_laboratory"));
    let light = plot_style(&scheme_by_id("white_paper"));
    assert_ne!(dark.background, light.background);
    assert_ne!(dark.curve, light.curve);
    for (name, style) in [("dark", dark), ("light", light)] {
        assert!(
            style.curve[0] != style.curve[1] || style.curve[1] != style.curve[2],
            "{name} curve should be colored, not grayscale"
        );
    }

    let dir = std::env::temp_dir().join(format!("localcas-styled-plot-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let dark_path = dir.join("dark.png");
    let light_path = dir.join("light.png");

    let r = send_styled_plot(&mut worker, 40, &dark_path, dark);
    assert!(r.ok, "dark styled plot failed: {:?}", r.error);
    assert_eq!(
        r.image_path.as_deref(),
        Some(dark_path.to_string_lossy().as_ref())
    );
    let dark_img = decode_png(&dark_path).expect("dark plot PNG decodes");
    assert!(
        all_pixels_opaque(&dark_img),
        "worker must composite the plot onto its background"
    );
    assert!(
        has_exact_pixel(&dark_img, dark.background),
        "dark plot is missing its background color {:?}",
        dark.background
    );
    assert!(
        has_exact_pixel(&dark_img, dark.curve),
        "dark plot is missing its curve color {:?}",
        dark.curve
    );

    let r = send_styled_plot(&mut worker, 41, &light_path, light);
    assert!(r.ok, "light styled plot failed: {:?}", r.error);
    assert_eq!(
        r.image_path.as_deref(),
        Some(light_path.to_string_lossy().as_ref())
    );
    let light_img = decode_png(&light_path).expect("light plot PNG decodes");
    assert!(all_pixels_opaque(&light_img));
    assert!(
        has_exact_pixel(&light_img, light.background),
        "light plot is missing its background color {:?}",
        light.background
    );
    assert!(
        has_exact_pixel(&light_img, light.curve),
        "light plot is missing its curve color {:?}",
        light.curve
    );
    assert!(
        !has_exact_pixel(&light_img, dark.background),
        "light plot should not contain the dark background"
    );
    assert_ne!(
        dark_img.rgba, light_img.rgba,
        "two different PlotStyles must produce different images"
    );

    // Legacy request without a style still renders normally.
    let legacy_path = dir.join("legacy.png");
    let _ = std::fs::remove_file(&legacy_path);
    let response = worker.send(&Request::Eval {
        id: 42,
        kind: EvalKind::Plot,
        code: "plot(sin(x), (x, -5, 5))".into(),
        name: None,
        plot_path: Some(legacy_path.to_string_lossy().into_owned()),
        plot_style: None,
        replay: false,
    });
    let r = expect_result(response);
    assert!(r.ok, "legacy unstyled plot failed: {:?}", r.error);
    let legacy_img = decode_png(&legacy_path).expect("legacy plot PNG decodes");
    assert!(legacy_img.width > 0 && legacy_img.height > 0);

    let _ = std::fs::remove_dir_all(&dir);
}
