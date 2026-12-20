use std::sync::Arc;

/// The localcas logo, rendered from `packaging/localcas.svg` and embedded into
/// the binary for the window icon and fallback header branding.
pub const LOGO_PNG: &[u8] = include_bytes!("../../packaging/localcas.png");

/// Dedicated simplified header mark (transparent RGBA PNG) sized for crisp
/// rendering at 24–28 logical pixels on 1x/HiDPI/fractional displays.
pub const HEADER_MARK_PNG: &[u8] = include_bytes!("../../packaging/localcas-mark.png");

const LOGO_TEXTURE_NAME: &str = "localcas_logo";
const HEADER_MARK_TEXTURE_NAME: &str = "localcas_header_mark";

/// Linear filtering with mipmap minification where the backend supports it
/// (egui_glow), which keeps the small header mark crisp at fractional scales.
pub const HEADER_MARK_TEXTURE_OPTIONS: egui::TextureOptions =
    egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));

fn decode_png_rgba(bytes: &[u8], label: &str) -> Result<(u32, u32, Vec<u8>), String> {
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|err| format!("could not decode {label}: {err}"))?;
    let rgba = image.to_rgba8();
    let (width, height) = (rgba.width(), rgba.height());
    if width == 0 || height == 0 {
        return Err(format!("{label} has no pixels"));
    }
    Ok((width, height, rgba.into_raw()))
}

fn decode_logo_rgba() -> Result<(u32, u32, Vec<u8>), String> {
    decode_png_rgba(LOGO_PNG, "embedded localcas logo")
}

fn decode_header_mark_rgba_from_bytes(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let (width, height, rgba) = decode_png_rgba(bytes, "embedded localcas header mark")?;
    if width != height {
        return Err(format!(
            "embedded localcas header mark must be square, got {width}x{height}"
        ));
    }
    if width < 64 {
        return Err(format!(
            "embedded localcas header mark must be at least 64px for HiDPI, got {width}x{height}"
        ));
    }
    if width >= 256 {
        return Err(format!(
            "embedded localcas header mark must be smaller than the 256px logo tile, got {width}x{height}"
        ));
    }
    let mut has_transparent = false;
    let mut has_opaque = false;
    for pixel in rgba.as_chunks::<4>().0 {
        if pixel[3] == 0 {
            has_transparent = true;
        } else if pixel[3] == 255 {
            has_opaque = true;
        }
        if has_transparent && has_opaque {
            break;
        }
    }
    if !has_transparent {
        return Err("embedded localcas header mark must have transparent pixels".to_string());
    }
    if !has_opaque {
        return Err("embedded localcas header mark must have opaque pixels".to_string());
    }
    Ok((width, height, rgba))
}

fn decode_header_mark_rgba() -> Result<(u32, u32, Vec<u8>), String> {
    decode_header_mark_rgba_from_bytes(HEADER_MARK_PNG)
}

pub fn window_icon() -> Option<Arc<egui::IconData>> {
    let (width, height, rgba) = decode_logo_rgba().ok()?;
    Some(Arc::new(egui::IconData {
        rgba,
        width,
        height,
    }))
}

pub fn logo_color_image() -> Result<egui::ColorImage, String> {
    let (width, height, rgba) = decode_logo_rgba()?;
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [width as usize, height as usize],
        &rgba,
    ))
}

pub fn load_logo_texture(ctx: &egui::Context) -> Result<egui::TextureHandle, String> {
    Ok(ctx.load_texture(
        LOGO_TEXTURE_NAME,
        logo_color_image()?,
        egui::TextureOptions::LINEAR,
    ))
}

pub fn header_mark_color_image() -> Result<egui::ColorImage, String> {
    let (width, height, rgba) = decode_header_mark_rgba()?;
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [width as usize, height as usize],
        &rgba,
    ))
}

pub fn load_header_mark_texture(ctx: &egui::Context) -> Result<egui::TextureHandle, String> {
    Ok(ctx.load_texture(
        HEADER_MARK_TEXTURE_NAME,
        header_mark_color_image()?,
        HEADER_MARK_TEXTURE_OPTIONS,
    ))
}

#[cfg(test)]
mod tests {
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
        let (mark_w, mark_h, mark_rgba) =
            decode_header_mark_rgba().expect("header mark should decode");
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
}
