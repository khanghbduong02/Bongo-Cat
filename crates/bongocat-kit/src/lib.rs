#![forbid(unsafe_code)]

//! Custom picture kits: poses, input style, keyboard templates and kit files.
//!
//! A kit is the product's alternative to a Live2D model. The creator supplies
//! four pose pictures (idle, left paw down, right paw down, both paws down) and
//! optional blink and mouth-open pictures. The product supplies the input layer
//! itself: a styled keyboard and mouse whose key zones, glow and labels are
//! always drawn by the product, so per-key feedback stays exact even when the
//! creator puts a picture of their own keyboard underneath.
//!
//! This crate is deliberately platform-neutral and has no GPU or UI code. It
//! owns everything that can be decided without a window: the `kit.json`
//! schema, PNG validation and warnings, the built-in keyboard and mouse
//! templates, the palm split and key mapping, pose selection from pressed
//! input, and reading or writing the single-file kit archive.
//!
//! The first consumer is the kit editor and the picture renderer; both read a
//! validated [`Kit`] and never re-parse the folder themselves.

mod color;
mod error;
mod geometry;
mod images;
mod keys;
mod kit;
mod layout;
mod mapping;
mod pose;
mod reference;
mod schema;
mod style;
#[cfg(test)]
mod tests;

pub use color::Rgba;
pub use error::{KitDiagnostic, KitError};
pub use geometry::{MINIMUM_LAYER_WIDTH_PERCENT, NormalizedRect, Placement};
pub use images::{
    ImageInfo, KitWarning, MINIMUM_RECOMMENDED_INPUT_DIMENSION, MINIMUM_RECOMMENDED_POSE_DIMENSION,
    RECOMMENDED_POSE_DIMENSION,
};
pub use keys::{KeyCode, PawSide, WASD_KEYS};
pub use kit::{KIT_ARCHIVE_EXTENSION, KIT_ENTRY_FILE, Kit, KitLimits};
pub use layout::{
    GAMING_CLUSTER_KEYS, KeyPlacement, KeyZone, KeyboardGeometry, KeyboardLayout, KeyboardSize,
    MOUSE_TEMPLATE_ASPECT_RATIO, MouseLayout, MouseZone, MouseZoneRect, mouse_template,
    mouse_zone_for_button,
};
pub use mapping::{
    KeyMapping, MAXIMUM_SPLIT_X_PERCENT, MINIMUM_SPLIT_X_PERCENT, gamepad_button_side,
    mouse_button_side,
};
pub use pose::{KitInput, Pose, WheelDirection};
pub use schema::{
    InputConfig, KIT_SCHEMA_VERSION, KitManifest, MAXIMUM_AUTHOR_CHARS, MAXIMUM_DESCRIPTION_CHARS,
    MAXIMUM_KIT_NAME_CHARS, PoseRole, PoseSet,
};
pub use style::{InputStyle, InputTheme, KeyShape};
