//! Decoded kit pictures, kept in premultiplied RGBA.
//!
//! Every picture a kit stores is a PNG. Decoding happens once when a kit is
//! prepared, and the pixels are converted to premultiplied RGBA immediately:
//! the rasterizer blends and interpolates in premultiplied space, which is what
//! keeps a transparent edge from picking up the colour of the invisible texels
//! beside it.

use std::sync::Arc;

use crate::PictureRenderError;

/// A decoded picture in premultiplied RGBA8.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureImage {
    pub width: u32,
    pub height: u32,
    pixels: Arc<[u8]>,
}

impl PictureImage {
    /// Decode one PNG from kit bytes.
    pub fn from_png(bytes: &[u8]) -> Result<Self, PictureRenderError> {
        let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
            .map_err(|error| {
                PictureRenderError::new(format!("kit picture cannot be decoded: {error}"))
            })?
            .to_rgba8();
        Self::from_straight_rgba(image.width(), image.height(), image.as_raw())
            .ok_or_else(|| PictureRenderError::new("kit picture has no pixels"))
    }

    /// Build a picture from straight-alpha RGBA8 bytes.
    pub fn from_straight_rgba(width: u32, height: u32, pixels: &[u8]) -> Option<Self> {
        let expected = usize::try_from(width)
            .ok()?
            .checked_mul(usize::try_from(height).ok()?)?
            .checked_mul(4)?;
        if width == 0 || height == 0 || pixels.len() != expected {
            return None;
        }
        let mut premultiplied = Vec::with_capacity(expected);
        for pixel in pixels.chunks_exact(4) {
            let alpha = u16::from(pixel[3]);
            for channel in &pixel[..3] {
                premultiplied.push(((u16::from(*channel) * alpha + 127) / 255) as u8);
            }
            premultiplied.push(pixel[3]);
        }
        Some(Self {
            width,
            height,
            pixels: Arc::from(premultiplied),
        })
    }

    /// The premultiplied RGBA8 pixels, row-major.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// A copy reduced to fit within `max_width` × `max_height`.
    ///
    /// The overlay never draws a picture larger than its rendered layout, so a
    /// kit authored at 4096 px does not need to hold 4096-px pixels in memory.
    /// Pictures already inside the box are shared instead of copied. Sampling
    /// stays in premultiplied space, so reduced transparent edges stay clean.
    pub(crate) fn downscaled_to(self: &Arc<Self>, max_width: u32, max_height: u32) -> Arc<Self> {
        let width = self.width.min(max_width.max(1));
        let height = self.height.min(max_height.max(1));
        if width == self.width && height == self.height {
            return Arc::clone(self);
        }
        let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height {
            for x in 0..width {
                let u = (x as f32 + 0.5) / width as f32;
                let v = (y as f32 + 0.5) / height as f32;
                for channel in self.sample(u, v) {
                    pixels.push((channel.clamp(0.0, 1.0) * 255.0).round() as u8);
                }
            }
        }
        Arc::new(Self {
            width,
            height,
            pixels: Arc::from(pixels),
        })
    }

    /// One bilinear sample, with `u` and `v` normalized to the picture box.
    ///
    /// The result is premultiplied and in `0.0..=1.0` per channel. Sampling
    /// premultiplied texels and interpolating them as-is is what keeps a
    /// transparent neighbour from brightening an edge.
    pub(crate) fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let x = (u * self.width as f32 - 0.5).clamp(0.0, (self.width - 1) as f32);
        let y = (v * self.height as f32 - 0.5).clamp(0.0, (self.height - 1) as f32);
        let x0 = x.floor() as u32;
        let y0 = y.floor() as u32;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let tx = x - x0 as f32;
        let ty = y - y0 as f32;
        let corners = [
            (x0, y0, (1.0 - tx) * (1.0 - ty)),
            (x1, y0, tx * (1.0 - ty)),
            (x0, y1, (1.0 - tx) * ty),
            (x1, y1, tx * ty),
        ];
        let mut sample = [0.0_f32; 4];
        for (px, py, weight) in corners {
            let index = ((py * self.width + px) * 4) as usize;
            for (channel, value) in sample.iter_mut().enumerate() {
                *value += f32::from(self.pixels[index + channel]) / 255.0 * weight;
            }
        }
        sample
    }
}
