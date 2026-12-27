//! Rasterizing a picture snapshot into one premultiplied RGBA bitmap.
//!
//! The bitmap is what the overlay uploads unchanged: D3D11 and Metal differ in
//! almost everything, but they agree on a premultiplied RGBA texture, which is
//! what lets one rasterizer serve both backends. Rounded rectangles use one
//! coverage sample per pixel, like the plugin panel, because a key cap is small
//! and the frame is redrawn only on input edges.

use bongocat_kit::Rgba;

use crate::font::PictureFont;
use crate::image::PictureImage;
use crate::snapshot::{PictureLayer, PictureSnapshot, PixelRect};

/// A rendered kit frame, ready to upload as one texture.
#[derive(Clone, Debug, PartialEq)]
pub struct PictureBitmap {
    pub width: u32,
    pub height: u32,
    /// Row-major premultiplied RGBA8, `width * height * 4` bytes.
    pub pixels: Vec<u8>,
}

impl PictureBitmap {
    pub fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0 || self.pixels.is_empty()
    }
}

/// Rasterize `snapshot`, drawing key labels only when a font is available.
pub fn render_picture(snapshot: &PictureSnapshot, font: Option<&PictureFont>) -> PictureBitmap {
    let mut canvas = Canvas::new(snapshot.width.max(1), snapshot.height.max(1));
    for layer in &snapshot.layers {
        match layer {
            PictureLayer::Image {
                image,
                rect,
                opacity,
            } => canvas.draw_image(image, *rect, *opacity),
            PictureLayer::RoundedRect {
                rect,
                radius,
                color,
            } => {
                canvas.fill_rounded_rect(*rect, *radius, color_components(*color));
            }
            PictureLayer::Label { text, rect, color } => {
                if let Some(font) = font {
                    canvas.draw_label(font, text, *rect, color_components(*color));
                }
            }
        }
    }
    PictureBitmap {
        width: canvas.width,
        height: canvas.height,
        pixels: canvas.pixels,
    }
}

fn color_components(color: Rgba) -> [f32; 4] {
    [
        f32::from(color.r) / 255.0,
        f32::from(color.g) / 255.0,
        f32::from(color.b) / 255.0,
        f32::from(color.a) / 255.0,
    ]
}

struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Canvas {
    fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; width as usize * height as usize * 4],
        }
    }

    fn blend_premultiplied(&mut self, x: i64, y: i64, source: [f32; 4]) {
        if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 {
            return;
        }
        let alpha = source[3].clamp(0.0, 1.0);
        if alpha <= 0.0 {
            return;
        }
        let index = (y as usize * self.width as usize + x as usize) * 4;
        let inverse = 1.0 - alpha;
        for (channel, value) in source.iter().take(3).enumerate() {
            let destination = f32::from(self.pixels[index + channel]) / 255.0;
            self.pixels[index + channel] =
                ((value.clamp(0.0, 1.0) + destination * inverse).clamp(0.0, 1.0) * 255.0).round()
                    as u8;
        }
        let destination_alpha = f32::from(self.pixels[index + 3]) / 255.0;
        self.pixels[index + 3] =
            ((alpha + destination_alpha * inverse).clamp(0.0, 1.0) * 255.0).round() as u8;
    }

    fn blend(&mut self, x: i64, y: i64, color: [f32; 4]) {
        let alpha = color[3].clamp(0.0, 1.0);
        self.blend_premultiplied(
            x,
            y,
            [
                color[0].clamp(0.0, 1.0) * alpha,
                color[1].clamp(0.0, 1.0) * alpha,
                color[2].clamp(0.0, 1.0) * alpha,
                alpha,
            ],
        );
    }

    fn draw_image(&mut self, image: &PictureImage, rect: PixelRect, opacity: f32) {
        let opacity = opacity.clamp(0.0, 1.0);
        if rect.width <= 0.0 || rect.height <= 0.0 || opacity <= 0.0 {
            return;
        }
        let x0 = rect.x.floor() as i64;
        let y0 = rect.y.floor() as i64;
        let x1 = rect.right().ceil() as i64;
        let y1 = rect.bottom().ceil() as i64;
        for y in y0..y1 {
            if y < 0 || y >= self.height as i64 {
                continue;
            }
            for x in x0..x1 {
                if x < 0 || x >= self.width as i64 {
                    continue;
                }
                let u = ((x as f32 + 0.5 - rect.x) / rect.width).clamp(0.0, 1.0);
                let v = ((y as f32 + 0.5 - rect.y) / rect.height).clamp(0.0, 1.0);
                let sample = image.sample(u, v);
                let sample = [
                    sample[0] * opacity,
                    sample[1] * opacity,
                    sample[2] * opacity,
                    sample[3] * opacity,
                ];
                if sample[3] > 0.0 {
                    self.blend_premultiplied(x, y, sample);
                }
            }
        }
    }

    fn fill_rounded_rect(&mut self, rect: PixelRect, radius: f32, color: [f32; 4]) {
        let x0 = rect.x.floor() as i64;
        let y0 = rect.y.floor() as i64;
        let x1 = rect.right().ceil() as i64;
        let y1 = rect.bottom().ceil() as i64;
        let radius = radius.max(0.0);
        for y in y0..y1 {
            for x in x0..x1 {
                let coverage = rounded_coverage(x as f32 + 0.5, y as f32 + 0.5, rect, radius);
                if coverage <= 0.0 {
                    continue;
                }
                let mut painted = color;
                painted[3] *= coverage;
                self.blend(x, y, painted);
            }
        }
    }

    fn draw_label(&mut self, font: &PictureFont, text: &str, rect: PixelRect, color: [f32; 4]) {
        if rect.width <= 0.0 || rect.height <= 0.0 || color[3] <= 0.0 {
            return;
        }
        let size = label_size(font, text, rect);
        if size <= 0.0 {
            return;
        }
        let width = font.measure(text, size);
        let x = rect.x + (rect.width - width) / 2.0;
        let baseline = centered_text_y(font, text, size, rect) + font.line_metrics(size).ascent;
        let mut pen = x;
        for character in text.chars() {
            if !font.has_glyph(character) {
                continue;
            }
            let (glyph, bitmap) = font.rasterize(character, size);
            if !bitmap.is_empty() {
                for row in 0..glyph.height {
                    for column in 0..glyph.width {
                        let coverage = f32::from(bitmap[row * glyph.width + column]) / 255.0;
                        if coverage <= 0.0 {
                            continue;
                        }
                        let px = pen + glyph.xmin as f32 + column as f32;
                        let py = baseline - glyph.ymin as f32 - glyph.height as f32 + row as f32;
                        let mut painted = color;
                        painted[3] *= coverage;
                        self.blend(px.round() as i64, py.round() as i64, painted);
                    }
                }
            }
            pen += glyph.advance_width;
        }
    }
}

/// Pick a label size that fits the key cap, or `0.0` when it would be unreadable.
fn label_size(font: &PictureFont, text: &str, rect: PixelRect) -> f32 {
    let mut size = (rect.height * 0.42).clamp(4.0, 48.0);
    let width = font.measure(text, size);
    if width > rect.width * 0.86 && width > 0.0 {
        size *= rect.width * 0.86 / width;
    }
    if size < 3.0 { 0.0 } else { size }
}

fn centered_text_y(font: &PictureFont, text: &str, size: f32, row: PixelRect) -> f32 {
    let ascent = font.line_metrics(size).ascent;
    let mut ink_top = f32::INFINITY;
    let mut ink_bottom = f32::NEG_INFINITY;
    for character in text.chars().filter(|character| font.has_glyph(*character)) {
        let (metrics, _) = font.rasterize(character, size);
        if metrics.width == 0 || metrics.height == 0 {
            continue;
        }
        ink_top = ink_top.min(ascent - metrics.ymin as f32 - metrics.height as f32);
        ink_bottom = ink_bottom.max(ascent - metrics.ymin as f32);
    }
    if !ink_top.is_finite() {
        return row.y + (row.height - (ascent - font.line_metrics(size).descent)) / 2.0;
    }
    row.y + (row.height - (ink_bottom - ink_top)) / 2.0 - ink_top
}

/// The fraction of a pixel inside a rounded rectangle.
fn rounded_coverage(px: f32, py: f32, rect: PixelRect, radius: f32) -> f32 {
    if px < rect.x || py < rect.y || px >= rect.right() || py >= rect.bottom() {
        return 0.0;
    }
    let radius = radius.min(rect.width / 2.0).min(rect.height / 2.0).max(0.0);
    if radius <= 0.0 {
        return 1.0;
    }
    let corners = [
        (rect.x + radius, rect.y + radius, -1.0, -1.0),
        (rect.right() - radius, rect.y + radius, 1.0, -1.0),
        (rect.x + radius, rect.bottom() - radius, -1.0, 1.0),
        (rect.right() - radius, rect.bottom() - radius, 1.0, 1.0),
    ];
    for (cx, cy, sign_x, sign_y) in corners {
        let inside_x = if sign_x < 0.0 { px < cx } else { px > cx };
        let inside_y = if sign_y < 0.0 { py < cy } else { py > cy };
        if inside_x && inside_y {
            let dx = px - cx;
            let dy = py - cy;
            let distance = (dx * dx + dy * dy).sqrt();
            return (radius + 0.5 - distance).clamp(0.0, 1.0);
        }
    }
    1.0
}
