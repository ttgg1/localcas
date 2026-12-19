use std::sync::Arc;

/// The localcas logo, rendered from `packaging/localcas.svg` and embedded into
/// the binary for the window icon and in-app header branding.
pub const LOGO_PNG: &[u8] = include_bytes!("../../packaging/localcas.png");

const LOGO_TEXTURE_NAME: &str = "localcas_logo";

fn decode_logo_rgba() -> Result<(u32, u32, Vec<u8>), String> {
    let image = image::load_from_memory_with_format(LOGO_PNG, image::ImageFormat::Png)
        .map_err(|err| format!("could not decode embedded localcas logo: {err}"))?;
    let rgba = image.to_rgba8();
    let (width, height) = (rgba.width(), rgba.height());
    if width == 0 || height == 0 {
        return Err("embedded localcas logo has no pixels".to_string());
    }
    Ok((width, height, rgba.into_raw()))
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
}
