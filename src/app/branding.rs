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
#[path = "branding_tests.rs"]
mod tests;
