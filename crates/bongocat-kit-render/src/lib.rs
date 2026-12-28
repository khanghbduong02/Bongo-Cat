#![forbid(unsafe_code)]

//! Drawing a validated picture kit into one bitmap the overlay can upload.
//!
//! The kit crate decides what a kit is allowed to contain; this crate decides
//! what one frame of it looks like. It is platform-neutral and holds no GPU,
//! window or overlay dependency: a [`PreparedPicture`] decodes a validated
//! [`Kit`] once, a [`PictureSnapshot`] turns the pressed inputs into an ordered
//! draw list, and [`render_picture`] rasterizes that list into a premultiplied
//! RGBA bitmap. The two native overlay backends only upload that bitmap and draw
//! one quad in place of the Live2D model, so the keyboard zones, glow, labels
//! and poses stay identical on Windows and macOS.
//!
//! [`PictureRenderer`] is what the overlay drives per tick: it watches the
//! active kit from application state and the pressed inputs from the runtime
//! snapshot, and rebuilds the bitmap only when the kit, the pose or the pressed
//! set changes. [`PictureKitHandle`] is the shared slot the application
//! publishes a successfully imported kit into and the overlay reads from.

use std::collections::BTreeSet;
use std::sync::{Arc, PoisonError, RwLock};

use bongocat_input::InputControl;
use bongocat_kit::{KeyCode, Kit, KitInput, Pose};

mod font;
mod image;
mod paint;
mod snapshot;
#[cfg(test)]
mod tests;

pub use font::PictureFont;
pub use image::PictureImage;
pub use paint::{PictureBitmap, render_picture};
pub use snapshot::{PictureLayer, PictureSnapshot, PixelRect, PreparedPicture};

/// Largest width the rasterizer draws at, in pixels.
///
/// Pose canvases may be up to 4096 on a side. A picture kit is drawn only when
/// the kit, pose or pressed set changes, but the bitmap still travels to the GPU
/// and sits in overlay memory, so the render is capped at a width that stays
/// sharp at the overlay's own size without holding a 4096-pixel surface.
pub const MAXIMUM_RENDER_WIDTH: u32 = 1024;

/// Why a validated kit could not be prepared for drawing.
///
/// A kit that passed [`Kit::open`] carries decodable PNGs for every referenced
/// picture, so this is a safety net rather than a user-facing error: the
/// overlay keeps showing the model when it happens.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{message}")]
pub struct PictureRenderError {
    pub message: String,
}

impl PictureRenderError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// The active kit shared by the application and the overlay.
///
/// The application owns one handle and publishes a newly imported kit into it;
/// the overlay clones the handle at startup and reads the current kit on every
/// tick. The slot holds an `Arc<Kit>` so a tick never clones the kit's files and
/// `Arc::ptr_eq` tells a new import apart from the same kit.
#[derive(Clone, Default)]
pub struct PictureKitHandle {
    active: Arc<RwLock<Option<Arc<Kit>>>>,
}

impl PictureKitHandle {
    /// Make `kit` the current picture, or clear the picture with `None`.
    pub fn publish(&self, kit: Option<Arc<Kit>>) {
        let mut active = self.active.write().unwrap_or_else(PoisonError::into_inner);
        *active = kit;
    }

    /// The current picture, if a kit has been imported in this session.
    pub fn current(&self) -> Option<Arc<Kit>> {
        self.active
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// Translate the runtime's held controls into the kit input vocabulary.
///
/// Keys the keyboard templates cannot draw (media keys, the globe key, keys
/// outside the 104-key set) are dropped rather than guessed at. The keyboard
/// and gamepad ignore switches match the model's own input filters, so a user
/// who turned off keyboard paws does not have the picture react to keys either.
/// Mouse wheel steps are momentary events and have no held state in the runtime
/// snapshot, so they do not appear here yet.
pub fn pressed_kit_inputs(
    controls: &[InputControl],
    ignore_keyboard: bool,
    ignore_gamepad: bool,
) -> BTreeSet<KitInput> {
    controls
        .iter()
        .filter_map(|control| match control {
            InputControl::Key(key) if !ignore_keyboard => {
                KeyCode::from_hid_usage(key.hid_usage()).map(KitInput::Key)
            }
            InputControl::Mouse(button) => Some(KitInput::Mouse(*button)),
            InputControl::Gamepad(button) if !ignore_gamepad => {
                Some(KitInput::Gamepad(button.button))
            }
            _ => None,
        })
        .collect()
}

struct ActivePicture {
    kit: Arc<Kit>,
    prepared: PreparedPicture,
    pose: Pose,
    pressed: BTreeSet<KitInput>,
    bitmap: Arc<PictureBitmap>,
}

/// The overlay's picture frame cache.
///
/// The overlay hands it the active kit and the pressed kit inputs every tick.
/// Decoding a kit and rasterizing a frame both cost real time, so both happen
/// only when their inputs change: a new kit is prepared once, and a frame is
/// redrawn only when the pose or the pressed set differs from the one on
/// screen. A kit that fails to prepare is remembered and reported once until a
/// different kit arrives, so a bad file cannot force a decode attempt per frame.
pub struct PictureRenderer {
    font: Option<Option<PictureFont>>,
    active: Option<ActivePicture>,
    rejected: Option<Arc<Kit>>,
}

impl PictureRenderer {
    /// Create a renderer that loads the platform's text face on the first draw.
    ///
    /// Key labels need a font and a kit needs a frame; deferring the font load
    /// keeps startup free of a file read and font parse for users who never
    /// import a kit.
    pub fn new() -> Self {
        Self {
            font: None,
            active: None,
            rejected: None,
        }
    }

    /// Create a renderer with a fixed text face, or none at all for tests.
    pub fn with_font(font: Option<PictureFont>) -> Self {
        Self {
            font: Some(font),
            active: None,
            rejected: None,
        }
    }

    /// Offer the current kit and pressed inputs; returns whether the frame changed.
    ///
    /// `true` means the overlay must upload the new bitmap, or clear its
    /// picture layer when a kit was removed or could not be prepared.
    pub fn update(&mut self, kit: Option<Arc<Kit>>, pressed: &BTreeSet<KitInput>) -> bool {
        let Some(kit) = kit else {
            self.rejected = None;
            return self.active.take().is_some();
        };
        let same_kit = self
            .active
            .as_ref()
            .is_some_and(|active| Arc::ptr_eq(&active.kit, &kit));
        if !same_kit {
            if self
                .rejected
                .as_ref()
                .is_some_and(|rejected| Arc::ptr_eq(rejected, &kit))
            {
                return false;
            }
            let prepared = match PreparedPicture::new(&kit) {
                Ok(prepared) => prepared,
                Err(_) => {
                    self.rejected = Some(kit);
                    return self.active.take().is_some();
                }
            };
            self.rejected = None;
            let snapshot = prepared.snapshot(pressed);
            let bitmap = self.render(&snapshot);
            self.active = Some(ActivePicture {
                kit,
                prepared,
                pose: snapshot.pose,
                pressed: pressed.clone(),
                bitmap,
            });
            return true;
        }
        let active = self.active.as_ref().expect("checked above");
        if active.pressed == *pressed {
            return false;
        }
        let snapshot = active.prepared.snapshot(pressed);
        let bitmap = self.render(&snapshot);
        let active = self.active.as_mut().expect("checked above");
        active.pose = snapshot.pose;
        active.pressed = pressed.clone();
        active.bitmap = bitmap;
        true
    }

    /// Rasterize one snapshot, loading the platform text face only when the
    /// frame has key labels to draw.
    fn render(&mut self, snapshot: &PictureSnapshot) -> Arc<PictureBitmap> {
        let labels = snapshot
            .layers
            .iter()
            .any(|layer| matches!(layer, PictureLayer::Label { .. }));
        let font = if labels {
            self.font.get_or_insert_with(PictureFont::platform).as_ref()
        } else {
            None
        };
        Arc::new(render_picture(snapshot, font))
    }

    /// The frame the overlay draws, or `None` when no picture is active.
    pub fn bitmap(&self) -> Option<&Arc<PictureBitmap>> {
        self.active.as_ref().map(|active| &active.bitmap)
    }

    /// The pose in the current frame.
    pub fn pose(&self) -> Option<Pose> {
        self.active.as_ref().map(|active| active.pose)
    }

    /// The pose canvas size of the current picture, for matching the window aspect.
    pub fn canvas_size(&self) -> Option<(u32, u32)> {
        self.active
            .as_ref()
            .map(|active| active.prepared.canvas_size())
    }
}

impl Default for PictureRenderer {
    fn default() -> Self {
        Self::new()
    }
}
