//! Portable part of dragging the right button to resize the model window.
//!
//! The old version (`src/pages/main/index.vue` on the `pre-refactor` branch)
//! implemented the same interaction on the model window: on pointer movement it
//! added `(movementX + movementY) * 0.5` to the window's scale percentage and
//! then set the window size to `model size * scale`. This module keeps the same
//! displacement-to-scale mapping and only narrows the result to the current
//! configuration contract: range `25–400%`, with no Shift requirement.
//!
//! The interaction shares its button with "right-click opens the menu", so a
//! drag counts as a resize only after the pointer moves beyond
//! [`RESIZE_DRAG_THRESHOLD`]; a right click released before the threshold stays
//! a menu click. The platform adapter owns the part that cannot be portable:
//! reading the pointer position, changing the native window size, and reporting
//! the final scale back to the configuration when the drag ends.
use crate::cover_window_dimension;

/// Pointer displacement beyond this counts as a resize, not a right click.
///
/// The threshold is a Euclidean distance and is always measured from the press
/// point, so a slow drag is not mistaken for a click because one frame moved
/// little, and a small wobble is not mistaken for a drag because of cumulative
/// movement.
pub(crate) const RESIZE_DRAG_THRESHOLD: f64 = 3.0;

/// Scale percentage per pointer pixel.
///
/// Keeps the old `(movementX + movementY) * 0.5` factor: dragging down-right
/// enlarges, dragging up-left shrinks, and dragging up-right or down-left makes
/// the two components cancel out.
pub(crate) const RESIZE_DRAG_PERCENT_PER_PIXEL: f64 = 0.5;

/// Scale range a drag can reach.
///
/// Matches the configuration contract (`OverlayConfig::scale_percent`,
/// `OverlaySettings::is_valid`), so a drag result is always accepted by the
/// configuration and the settings slider always has a value it can show.
pub(crate) const MINIMUM_RESIZE_DRAG_SCALE_PERCENT: u16 = 25;
pub(crate) const MAXIMUM_RESIZE_DRAG_SCALE_PERCENT: u16 = 400;

/// Base window size at `100%` scale, in the same coordinate unit as the window
/// bounds.
///
/// Windows passes physical pixels after DPI conversion and macOS passes points,
/// so the drag state machine does not need to know about DPI; it only needs
/// `base` and its output size to use the same unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ResizeBase {
    width: f64,
    height: f64,
}

impl ResizeBase {
    /// Returns a base size only when both dimensions are finite positive numbers.
    pub(crate) fn new(width: f64, height: f64) -> Option<Self> {
        (width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0)
            .then_some(Self { width, height })
    }

    /// Window size this base produces at a scale percentage.
    pub(crate) fn dimensions(self, scale_percent: u16) -> (u32, u32) {
        let factor = f64::from(scale_percent) / 100.0;
        (
            cover_window_dimension(self.width * factor),
            cover_window_dimension(self.height * factor),
        )
    }

    /// Scale percentage for a window width.
    ///
    /// A drag starts from the window's **actual** size, not from the configured
    /// value: window geometry and `overlay.scale_percent` are not always in sync
    /// (after a user drag, a monitor DPI change, or a hand-edited configuration),
    /// and using the configured value as the start would make the first pointer
    /// move jump the window to another size. The value derived here is also
    /// clamped to the configuration contract, so what a drag writes back at the
    /// end is always valid.
    pub(crate) fn scale_percent_for_width(self, width: u32) -> u16 {
        let requested = f64::from(width) / self.width * 100.0;
        requested.round().clamp(
            f64::from(MINIMUM_RESIZE_DRAG_SCALE_PERCENT),
            f64::from(MAXIMUM_RESIZE_DRAG_SCALE_PERCENT),
        ) as u16
    }
}

/// Window size one drag should apply.
///
/// The window origin is not handled here: drag resizing keeps the old
/// `setSize` behavior and leaves the top-left corner in place.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ResizeOutcome {
    pub(crate) scale_percent: u16,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

/// One right-button drag in progress.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ResizeDrag {
    origin: (f64, f64),
    base: ResizeBase,
    start_scale: u16,
    scale: u16,
    dragging: bool,
}

impl ResizeDrag {
    /// Records a right-button press. `pointer` uses the same coordinate space as
    /// [`Self::observe`].
    pub(crate) fn begin(pointer: (f64, f64), base: ResizeBase, scale_percent: u16) -> Self {
        Self {
            origin: pointer,
            base,
            start_scale: scale_percent,
            scale: scale_percent,
            dragging: false,
        }
    }

    /// Feeds one pointer position and returns the window size to apply.
    ///
    /// Returns `None` while the pointer has not passed the threshold or when the
    /// scale percentage (and therefore the size) did not change, so the caller
    /// does not touch the native window for pure jitter.
    pub(crate) fn observe(&mut self, pointer: (f64, f64)) -> Option<ResizeOutcome> {
        let dx = pointer.0 - self.origin.0;
        let dy = pointer.1 - self.origin.1;
        if !dx.is_finite() || !dy.is_finite() {
            return None;
        }
        if !self.dragging && (dx * dx + dy * dy).sqrt() <= RESIZE_DRAG_THRESHOLD {
            return None;
        }
        self.dragging = true;
        let requested = f64::from(self.start_scale) + (dx + dy) * RESIZE_DRAG_PERCENT_PER_PIXEL;
        let scale = requested.round().clamp(
            f64::from(MINIMUM_RESIZE_DRAG_SCALE_PERCENT),
            f64::from(MAXIMUM_RESIZE_DRAG_SCALE_PERCENT),
        ) as u16;
        if scale == self.scale {
            return None;
        }
        self.scale = scale;
        let (width, height) = self.dimensions();
        Some(ResizeOutcome {
            scale_percent: scale,
            width,
            height,
        })
    }

    /// Whether this drag has passed the threshold.
    ///
    /// The platform layer uses it to decide whether releasing opens the menu or
    /// ends the resize: a right click that passed the threshold is no longer a
    /// menu click, even if the scale did not change in the end.
    pub(crate) const fn dragging(&self) -> bool {
        self.dragging
    }

    /// Ends the drag and returns the scale percentage to write back to the
    /// configuration.
    ///
    /// Returns `None` when the threshold was never passed, or when it was passed
    /// but the scale did not actually change: the first case is a menu click and
    /// the second has no new value to persist.
    pub(crate) const fn finish(self) -> Option<u16> {
        if self.scale == self.start_scale {
            None
        } else {
            Some(self.scale)
        }
    }

    fn dimensions(&self) -> (u32, u32) {
        self.base.dimensions(self.scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> ResizeBase {
        ResizeBase::new(350.0, 350.0).expect("square base")
    }

    fn begin() -> ResizeDrag {
        ResizeDrag::begin((500.0, 400.0), base(), 100)
    }

    #[test]
    fn a_window_width_maps_back_to_the_scale_it_was_drawn_at() {
        let base = base();
        assert_eq!(base.scale_percent_for_width(350), 100);
        assert_eq!(base.scale_percent_for_width(700), 200);
        assert_eq!(base.scale_percent_for_width(175), 50);

        // Rounding is what keeps a box restored from state (which stores whole
        // pixels) from drifting by one percent on every drag.
        assert_eq!(base.scale_percent_for_width(357), 102);

        // A box that is not on the contract is still reported on it, so the
        // value a drag ends up writing back is always acceptable.
        assert_eq!(
            base.scale_percent_for_width(1),
            MINIMUM_RESIZE_DRAG_SCALE_PERCENT
        );
        assert_eq!(
            base.scale_percent_for_width(100_000),
            MAXIMUM_RESIZE_DRAG_SCALE_PERCENT
        );
    }

    #[test]
    fn a_drag_started_from_a_drifted_window_does_not_jump() {
        // The window was restored at 420px wide while the configuration still
        // says 100% (350px). A drag must start from 420, not from 350.
        let mut drag = ResizeDrag::begin((0.0, 0.0), base(), base().scale_percent_for_width(420));
        assert_eq!(drag.observe((0.0, 0.0)), None, "no move, no new size");
        assert_eq!(drag.finish(), None);

        // The first pointer move changes the scale relative to the real box.
        let mut drag = ResizeDrag::begin((0.0, 0.0), base(), base().scale_percent_for_width(420));
        let outcome = drag.observe((20.0, 20.0)).expect("dragged");
        assert_eq!(outcome.scale_percent, 140);
        assert_eq!(outcome.width, 490);
    }

    #[test]
    fn a_base_needs_two_positive_finite_dimensions() {
        assert!(ResizeBase::new(350.0, 200.0).is_some());
        assert!(ResizeBase::new(0.0, 200.0).is_none());
        assert!(ResizeBase::new(350.0, -1.0).is_none());
        assert!(ResizeBase::new(f64::NAN, 200.0).is_none());
        assert!(ResizeBase::new(350.0, f64::INFINITY).is_none());
    }

    #[test]
    fn a_right_click_that_does_not_move_never_resizes() {
        let mut drag = begin();
        assert_eq!(drag.observe((500.0, 400.0)), None);
        assert_eq!(drag.observe((501.0, 401.0)), None);
        assert!(!drag.dragging());
        assert_eq!(drag.finish(), None);
    }

    #[test]
    fn the_threshold_is_measured_from_the_press_point() {
        let mut drag = begin();
        // One frame moves little, but the cumulative displacement passes the
        // threshold, so it still counts as a drag.
        assert_eq!(drag.observe((502.0, 400.0)), None);
        assert!(!drag.dragging());
        let outcome = drag.observe((504.0, 400.0)).expect("past the threshold");
        assert!(drag.dragging());
        assert_eq!(outcome.scale_percent, 102);
        assert_eq!(outcome.width, 357);
        assert_eq!(outcome.height, 357);
    }

    #[test]
    fn dragging_down_right_grows_and_up_left_shrinks() {
        let mut grow = begin();
        let grown = grow.observe((600.0, 500.0)).expect("dragged");
        assert_eq!(grown.scale_percent, 200);
        assert_eq!((grown.width, grown.height), (700, 700));
        assert_eq!(grow.finish(), Some(200));

        let mut shrink = begin();
        let shrunk = shrink.observe((450.0, 350.0)).expect("dragged");
        assert_eq!(shrunk.scale_percent, 50);
        assert_eq!((shrunk.width, shrunk.height), (175, 175));
        assert_eq!(shrink.finish(), Some(50));

        let mut floor = begin();
        let floored = floor.observe((300.0, 300.0)).expect("dragged");
        assert_eq!(floored.scale_percent, MINIMUM_RESIZE_DRAG_SCALE_PERCENT);
        assert_eq!((floored.width, floored.height), (88, 88));
    }

    #[test]
    fn the_scale_is_clamped_to_the_configuration_contract() {
        let mut huge = begin();
        let outcome = huge.observe((5_000.0, 5_000.0)).expect("dragged");
        assert_eq!(outcome.scale_percent, MAXIMUM_RESIZE_DRAG_SCALE_PERCENT);
        assert_eq!(huge.finish(), Some(MAXIMUM_RESIZE_DRAG_SCALE_PERCENT));

        let mut tiny = begin();
        let outcome = tiny.observe((-5_000.0, -5_000.0)).expect("dragged");
        assert_eq!(outcome.scale_percent, MINIMUM_RESIZE_DRAG_SCALE_PERCENT);
        assert_eq!(tiny.finish(), Some(MINIMUM_RESIZE_DRAG_SCALE_PERCENT));
    }

    #[test]
    fn a_scale_that_does_not_change_reports_nothing() {
        let mut drag = begin();
        // Past the threshold, but the two displacements cancel out and the scale
        // does not change.
        assert_eq!(drag.observe((504.0, 396.0)), None);
        assert!(
            drag.dragging(),
            "a right click past the threshold is no longer a menu click"
        );
        assert_eq!(drag.finish(), None, "no new value to write back");
    }

    #[test]
    fn repeated_observations_at_one_position_apply_once() {
        let mut drag = begin();
        let first = drag.observe((600.0, 500.0)).expect("dragged");
        assert_eq!(drag.observe((600.0, 500.0)), None);
        assert_eq!(drag.finish(), Some(first.scale_percent));
    }

    #[test]
    fn diagonal_offsets_that_cancel_leave_the_scale_alone() {
        let mut drag = begin();
        assert_eq!(drag.observe((600.0, 300.0)), None);
        assert!(drag.dragging());
        assert_eq!(drag.finish(), None);
    }

    #[test]
    fn a_non_finite_pointer_position_is_ignored() {
        let mut drag = begin();
        assert_eq!(drag.observe((f64::NAN, 400.0)), None);
        assert_eq!(drag.observe((600.0, f64::INFINITY)), None);
        assert!(!drag.dragging());
    }

    #[test]
    fn an_extreme_aspect_ratio_still_produces_a_configurable_window() {
        let wide = ResizeBase::new(350.0, 64.0).expect("wide base");
        let mut drag = ResizeDrag::begin((0.0, 0.0), wide, 100);
        let outcome = drag.observe((-1_000.0, -1_000.0)).expect("dragged");
        assert_eq!(outcome.scale_percent, MINIMUM_RESIZE_DRAG_SCALE_PERCENT);
        assert_eq!(outcome.width, 88);
        assert_eq!(
            outcome.height, 64,
            "the minimum size wins over the computed 16 pixels"
        );
        assert!(
            crate::OverlayWindowBounds::new(0, 0, outcome.width, outcome.height)
                .validate()
                .is_ok()
        );
    }
}
