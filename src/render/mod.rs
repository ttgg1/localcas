mod latex;
mod png;
mod renderer;

pub use latex::{rasterize_latex, validate_latex, MathImage, MathStyle};
pub use png::{composite_over_background, decode_png, decode_png_on_background, DecodedImage};
pub use renderer::{display_size, MathRenderer, MathTextureState, MAX_MATH_TEXTURES};

#[cfg(test)]
use renderer::RasterResult;

#[cfg(test)]
mod tests;
