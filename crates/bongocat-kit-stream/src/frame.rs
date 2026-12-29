//! The shared slot between the overlay that draws a picture kit and the
//! localhost server that serves it to a browser source.

use bongocat_kit_render::PictureBitmap;
use std::sync::{Arc, Mutex, PoisonError};

/// One consistent view of the slot: the revision and the frame it belongs to.
#[derive(Clone)]
pub(crate) struct FrameSnapshot {
    pub(crate) revision: u64,
    pub(crate) bitmap: Option<Arc<PictureBitmap>>,
}

#[derive(Default)]
struct SlotState {
    revision: u64,
    bitmap: Option<Arc<PictureBitmap>>,
}

/// The newest picture kit frame, shared between the overlay session that
/// renders it and the stream server that serves it.
///
/// Cloning the slot shares one state. Publishing the same `Arc` again, or
/// `None` while no frame is active, is a no-op: a session may call
/// [`Self::publish`] whenever its renderer reports a change without moving the
/// revision for an unchanged picture. The revision starts at `0` and moves on
/// every change, so a browser source can tell a new picture, a new pose or a
/// cleared picture from the one it already holds.
#[derive(Clone, Default)]
pub struct KitStreamFrameSlot {
    state: Arc<Mutex<SlotState>>,
}

impl KitStreamFrameSlot {
    pub fn new() -> Self {
        Self::default()
    }

    /// Publish the current frame, or `None` when no picture is active.
    pub fn publish(&self, bitmap: Option<Arc<PictureBitmap>>) {
        let mut state = self.lock();
        let unchanged = match (&state.bitmap, &bitmap) {
            (None, None) => true,
            (Some(previous), Some(next)) => Arc::ptr_eq(previous, next),
            _ => false,
        };
        if unchanged {
            return;
        }
        state.bitmap = bitmap;
        state.revision = state.revision.saturating_add(1);
    }

    /// The current revision. Starts at `0` and moves on every change.
    pub fn revision(&self) -> u64 {
        self.lock().revision
    }

    /// The frame the overlay currently draws, or `None` when no picture is
    /// active.
    pub fn latest(&self) -> Option<Arc<PictureBitmap>> {
        self.lock().bitmap.clone()
    }

    /// The revision and its frame, read under one lock.
    pub(crate) fn snapshot(&self) -> FrameSnapshot {
        let state = self.lock();
        FrameSnapshot {
            revision: state.revision,
            bitmap: state.bitmap.clone(),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, SlotState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
