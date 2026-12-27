//! Normalized rectangles and layer placement on the kit canvas.
//!
//! Everything a renderer draws from a kit is expressed as a fraction of the
//! kit canvas, never in device pixels. The pose pictures define the canvas:
//! its aspect ratio is the pose image's width over height. The input layer is
//! placed by its top-left corner and its width; its height follows from the
//! template's own aspect ratio, so a keyboard picture never stretches.

use serde::{Deserialize, Serialize};

use crate::error::{KitDiagnostic, KitError};

/// Smallest allowed layer width, as a percent of the canvas width.
pub const MINIMUM_LAYER_WIDTH_PERCENT: u8 = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NormalizedRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl NormalizedRect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn right(self) -> f32 {
        self.x + self.width
    }

    pub const fn bottom(self) -> f32 {
        self.y + self.height
    }

    pub fn center_x(self) -> f32 {
        self.x + self.width / 2.0
    }

    pub fn center_y(self) -> f32 {
        self.y + self.height / 2.0
    }

    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }

    /// Whether two rectangles share interior area.
    ///
    /// Touching edges do not count: key cells sit edge to edge in the unit
    /// grid, and the renderer adds the visual gap from the style.
    pub fn overlaps(self, other: Self) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }
}

/// Where a layer sits on the kit canvas.
///
/// `x_percent` and `y_percent` place the top-left corner; `width_percent` is
/// the layer width relative to the canvas width. The renderer derives the
/// height from the template aspect ratio and the canvas aspect ratio.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    pub x_percent: u8,
    pub y_percent: u8,
    pub width_percent: u8,
}

impl Placement {
    pub const fn new(x_percent: u8, y_percent: u8, width_percent: u8) -> Self {
        Self {
            x_percent,
            y_percent,
            width_percent,
        }
    }

    /// The placement as a canvas-normalized rectangle.
    ///
    /// `template_aspect` is the layer's own width over height in its template
    /// (for example a 60% keyboard is 15 by 5 key units); `canvas_aspect` is
    /// the pose canvas width over height. The height fraction is
    /// `width_fraction * canvas_aspect / template_aspect` because the same
    /// physical height is a larger fraction of a taller canvas.
    pub fn rect(&self, template_aspect: f32, canvas_aspect: f32) -> NormalizedRect {
        let x = f32::from(self.x_percent) / 100.0;
        let y = f32::from(self.y_percent) / 100.0;
        let width = f32::from(self.width_percent) / 100.0;
        let height = width * canvas_aspect / template_aspect;
        NormalizedRect::new(x, y, width, height)
    }

    pub(crate) fn validate(&self, field: &str) -> Result<(), KitError> {
        if self.x_percent > 100 {
            return Err(out_of_range(format!(
                "{field}.x_percent must be 0..=100 (got {})",
                self.x_percent
            )));
        }
        if self.y_percent > 100 {
            return Err(out_of_range(format!(
                "{field}.y_percent must be 0..=100 (got {})",
                self.y_percent
            )));
        }
        if !(MINIMUM_LAYER_WIDTH_PERCENT..=100).contains(&self.width_percent) {
            return Err(out_of_range(format!(
                "{field}.width_percent must be {MINIMUM_LAYER_WIDTH_PERCENT}..=100 (got {})",
                self.width_percent
            )));
        }
        Ok(())
    }
}

pub(crate) fn out_of_range(detail: String) -> KitError {
    KitError::new(KitDiagnostic::KitFieldOutOfRange, None, detail)
}
