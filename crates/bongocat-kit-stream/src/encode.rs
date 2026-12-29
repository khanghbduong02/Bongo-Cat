//! PNG encoding of a picture frame.
//!
//! The overlay stores frames premultiplied, because that is what its GPU blend
//! expects. PNG stores straight alpha, so each colour channel is divided by
//! its alpha before encoding; a transparent pixel stays fully transparent and
//! an opaque pixel is copied unchanged.

use crate::KitStreamError;
use bongocat_kit_render::PictureBitmap;
use image::{ExtendedColorType, ImageEncoder as _, codecs::png::PngEncoder};

pub(crate) fn encode_png(bitmap: &PictureBitmap) -> Result<Vec<u8>, KitStreamError> {
    let expected = (bitmap.width as usize)
        .checked_mul(bitmap.height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| KitStreamError::new("picture frame dimensions are too large"))?;
    if bitmap.width == 0 || bitmap.height == 0 || bitmap.pixels.len() != expected {
        return Err(KitStreamError::new(
            "picture frame pixels do not match its size",
        ));
    }
    let straight = premultiplied_to_straight(&bitmap.pixels);
    let mut png = Vec::new();
    PngEncoder::new(&mut png)
        .write_image(
            &straight,
            bitmap.width,
            bitmap.height,
            ExtendedColorType::Rgba8,
        )
        .map_err(|error| {
            KitStreamError::new(format!("picture frame cannot be encoded as PNG: {error}"))
        })?;
    Ok(png)
}

fn premultiplied_to_straight(pixels: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixels.len());
    for pixel in pixels.chunks_exact(4) {
        let (red, green, blue, alpha) = (pixel[0], pixel[1], pixel[2], pixel[3]);
        let (red, green, blue) = if alpha == 0 {
            (0, 0, 0)
        } else if alpha == 255 {
            (red, green, blue)
        } else {
            (
                unpremultiply(red, alpha),
                unpremultiply(green, alpha),
                unpremultiply(blue, alpha),
            )
        };
        out.extend_from_slice(&[red, green, blue, alpha]);
    }
    out
}

fn unpremultiply(channel: u8, alpha: u8) -> u8 {
    let alpha = u32::from(alpha);
    ((u32::from(channel) * 255 + alpha / 2) / alpha).min(255) as u8
}
