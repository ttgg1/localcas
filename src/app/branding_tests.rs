use super::*;

#[test]
fn embedded_logo_decodes_as_square_rgba_with_transparency() {
    let (width, height, rgba) = decode_logo_rgba().expect("embedded logo should decode");
    assert!(width == height);
    assert!(width >= 128);
    assert_eq!(rgba.len(), (width * height * 4) as usize);
    assert_eq!(&rgba[0..4], &[0, 0, 0, 0]);
    assert!(rgba.as_chunks::<4>().0.iter().any(|pixel| pixel[3] == 255));
}

#[test]
fn window_icon_and_color_image_match_logo_dimensions() {
    let icon = window_icon().expect("window icon should be available");
    assert_eq!(icon.width, 256);
    assert_eq!(icon.height, 256);
    assert_eq!(icon.rgba.len(), 256 * 256 * 4);
    let color = logo_color_image().expect("logo color image should load");
    assert_eq!(color.resolution(), [256, 256]);
}

#[test]
fn embedded_header_mark_decodes_as_transparent_square_rgba_at_hidpi_size() {
    let (width, height, rgba) =
        decode_header_mark_rgba().expect("embedded header mark should decode");
    assert_eq!(width, height, "header mark must be square");
    assert!(width >= 64, "header mark must be at least 64px for HiDPI");
    assert!(
        width < 256,
        "header mark must be smaller than the 256px window logo"
    );
    assert_eq!(rgba.len(), (width * height * 4) as usize);
    assert_eq!(&rgba[0..4], &[0, 0, 0, 0]);
    let pixels = rgba.as_chunks::<4>().0;
    assert!(
        pixels.iter().any(|pixel| pixel[3] == 0),
        "header mark must have transparent pixels"
    );
    assert!(
        pixels.iter().any(|pixel| pixel[3] == 255),
        "header mark must have opaque pixels"
    );
}

#[test]
fn header_mark_is_distinct_from_window_logo_tile() {
    let (logo_w, logo_h, logo_rgba) = decode_logo_rgba().expect("logo should decode");
    let (mark_w, mark_h, mark_rgba) = decode_header_mark_rgba().expect("header mark should decode");
    assert_eq!((logo_w, logo_h), (256, 256));
    assert_ne!((mark_w, mark_h), (logo_w, logo_h));
    assert_ne!(HEADER_MARK_PNG, LOGO_PNG);
    assert_ne!(mark_rgba, logo_rgba);
}

#[test]
fn header_mark_color_image_and_texture_load_with_crisp_options() {
    let (width, height, _) = decode_header_mark_rgba().expect("header mark should decode");
    let color = header_mark_color_image().expect("header mark color image should load");
    assert_eq!(color.resolution(), [width as usize, height as usize]);
    let ctx = egui::Context::default();
    let texture = load_header_mark_texture(&ctx).expect("header mark texture should load");
    assert_eq!(texture.resolution(), [width as usize, height as usize]);
    assert_eq!(
        HEADER_MARK_TEXTURE_OPTIONS.mipmap_mode,
        Some(egui::TextureFilter::Linear),
        "header mark should request mipmap minification where supported"
    );
    assert_eq!(
        HEADER_MARK_TEXTURE_OPTIONS.magnification,
        egui::TextureFilter::Linear
    );
}

#[test]
fn malformed_header_mark_is_rejected() {
    assert!(decode_header_mark_rgba_from_bytes(b"not a png").is_err());
    // A 32x32 transparent RGBA PNG is too small for HiDPI header use.
    let small = make_png(32, 32, |_, _| [0, 0, 0, 0]);
    assert!(decode_header_mark_rgba_from_bytes(&small).is_err());
    // An opaque 128x128 PNG has no transparency.
    let opaque = make_png(128, 128, |_, _| [10, 20, 30, 255]);
    assert!(decode_header_mark_rgba_from_bytes(&opaque).is_err());
    // A non-square PNG must be rejected.
    let rectangular = make_png(128, 96, |x, y| {
        if x == 0 && y == 0 {
            [0, 0, 0, 0]
        } else {
            [10, 20, 30, 255]
        }
    });
    assert!(decode_header_mark_rgba_from_bytes(&rectangular).is_err());
}

fn make_png(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            rgba.extend_from_slice(&pixel(x, y));
        }
    }
    let image = image::RgbaImage::from_raw(width, height, rgba).expect("valid image buffer");
    let mut out = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut out, image::ImageFormat::Png)
        .expect("PNG encode");
    out.into_inner()
}
