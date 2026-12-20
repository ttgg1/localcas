use std::path::Path;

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

pub(super) fn decode_png_bytes(bytes: &[u8]) -> Result<DecodedImage, String> {
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|err| format!("failed to decode PNG: {err}"))?;
    let rgba = image.to_rgba8();
    Ok(DecodedImage {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}
