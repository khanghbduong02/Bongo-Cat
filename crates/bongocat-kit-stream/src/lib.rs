#![forbid(unsafe_code)]

//! Local output for OBS Studio's browser source: a small HTTP server that
//! serves the picture kit frame the overlay already rasterizes.
//!
//! OBS can capture the model window directly, but a transparent overlay needs
//! either a key colour or a window-mode background. A browser source avoids
//! both: the overlay publishes each new picture bitmap into a
//! [`KitStreamFrameSlot`], and [`KitStreamServer`] serves a transparent page on
//! `127.0.0.1` that swaps to the newest frame whenever the revision moves.
//!
//! Everything stays on localhost. The server has no external resources, no
//! telemetry and bounded request handling, and it stops when dropped.

mod encode;
mod frame;
mod page;
mod server;
#[cfg(test)]
mod tests;

pub use frame::KitStreamFrameSlot;
pub use server::KitStreamServer;

use std::fmt;

/// Why the local stream output could not start or encode a frame.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KitStreamError {
    detail: String,
}

impl KitStreamError {
    pub(crate) fn new(detail: impl Into<String>) -> Self {
        Self {
            detail: detail.into(),
        }
    }
}

impl fmt::Display for KitStreamError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.detail)
    }
}

impl std::error::Error for KitStreamError {}
