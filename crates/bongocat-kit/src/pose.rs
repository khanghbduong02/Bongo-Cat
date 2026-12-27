//! Poses and the input values that select them.

use bongocat_input::{GamepadButton, MouseButton};

use crate::keys::KeyCode;
use crate::schema::{PoseRole, PoseSet};

/// The four required pictures of a kit, selected by paw state.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Pose {
    Idle,
    LeftPaw,
    RightPaw,
    BothPaws,
}

impl Pose {
    pub const fn from_sides(left: bool, right: bool) -> Self {
        match (left, right) {
            (false, false) => Self::Idle,
            (true, false) => Self::LeftPaw,
            (false, true) => Self::RightPaw,
            (true, true) => Self::BothPaws,
        }
    }

    pub const fn role(self) -> PoseRole {
        match self {
            Self::Idle => PoseRole::Idle,
            Self::LeftPaw => PoseRole::LeftPaw,
            Self::RightPaw => PoseRole::RightPaw,
            Self::BothPaws => PoseRole::BothPaws,
        }
    }

    pub const fn name(self) -> &'static str {
        self.role().name()
    }

    pub fn reference(self, poses: &PoseSet) -> Option<&str> {
        self.role().reference(poses)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum WheelDirection {
    Up,
    Down,
}

/// One pressed control as the pose resolver sees it.
///
/// The kit crate uses its own typed key name instead of the runtime's raw HID
/// usage so a kit mapping can be resolved without building a runtime snapshot;
/// the key carries the same HID usage through [`KeyCode::hid_usage`].
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum KitInput {
    Key(KeyCode),
    Mouse(MouseButton),
    Wheel(WheelDirection),
    Gamepad(GamepadButton),
}
