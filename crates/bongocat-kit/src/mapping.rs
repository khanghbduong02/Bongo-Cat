//! Which paw each pressed control moves.
//!
//! Keyboard keys are split by one movable vertical line on the active keyboard
//! template: a key whose horizontal center is left of the line moves the left
//! paw, otherwise the right paw. WASD is pinned to the left paw by default so
//! moving the line for a different layout cannot take the movement keys away
//! from the left side; an explicit per-key override wins over both rules.
//!
//! A key the active template does not draw (F-keys on a 60% view, for example)
//! still moves a paw: it uses its physical side on the full keyboard template.
//! Mouse left button moves the left paw; every other mouse action the product
//! receives moves the right paw. Gamepad controls follow their physical side.

use bongocat_input::{GamepadButton, MouseButton};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use crate::error::KitError;
use crate::geometry::out_of_range;
use crate::keys::{KeyCode, PawSide, WASD_KEYS};
use crate::layout::{KeyboardSize, key_center_percent};
use crate::pose::{KitInput, Pose};

pub const MINIMUM_SPLIT_X_PERCENT: u8 = 10;
pub const MAXIMUM_SPLIT_X_PERCENT: u8 = 90;
const DEFAULT_SPLIT_X_PERCENT: u8 = 50;
const FULL_KEYBOARD_MIDPOINT_PERCENT: f32 = 50.0;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyMapping {
    /// Horizontal position of the split line, in percent of the active template
    /// width. `50` splits the board in half.
    pub split_x_percent: u8,
    /// Keep W, A, S and D on the left paw even when the split line crosses them.
    pub pin_wasd_left: bool,
    /// Per-key sides that win over the split line and the WASD pin.
    pub overrides: BTreeMap<KeyCode, PawSide>,
}

impl Default for KeyMapping {
    fn default() -> Self {
        Self {
            split_x_percent: DEFAULT_SPLIT_X_PERCENT,
            pin_wasd_left: true,
            overrides: BTreeMap::new(),
        }
    }
}

impl KeyMapping {
    pub fn validate(&self) -> Result<(), KitError> {
        if !(MINIMUM_SPLIT_X_PERCENT..=MAXIMUM_SPLIT_X_PERCENT).contains(&self.split_x_percent) {
            return Err(out_of_range(format!(
                "input.mapping.split_x_percent must be {MINIMUM_SPLIT_X_PERCENT}..={MAXIMUM_SPLIT_X_PERCENT} (got {})",
                self.split_x_percent
            )));
        }
        Ok(())
    }

    /// The paw `key` moves on the active keyboard template of `size`.
    pub fn side_for_key(&self, key: KeyCode, size: KeyboardSize) -> PawSide {
        if let Some(side) = self.overrides.get(&key) {
            return *side;
        }
        if self.pin_wasd_left && WASD_KEYS.contains(&key) {
            return PawSide::Left;
        }
        let line = f32::from(self.split_x_percent);
        if let Some(center) = key_center_percent(size, key) {
            return if center < line {
                PawSide::Left
            } else {
                PawSide::Right
            };
        }
        // Not drawn by the active template: keep the key's physical side on the
        // full keyboard so hiding a row never silently unbinds its keys.
        if let Some(center) = key_center_percent(KeyboardSize::Full, key) {
            return if center < FULL_KEYBOARD_MIDPOINT_PERCENT {
                PawSide::Left
            } else {
                PawSide::Right
            };
        }
        PawSide::Left
    }

    /// The paw `input` moves, or `None` when the input never moves a paw
    /// (an unknown extra mouse button).
    pub fn side_for_input(&self, input: KitInput, size: KeyboardSize) -> Option<PawSide> {
        match input {
            KitInput::Key(key) => Some(self.side_for_key(key, size)),
            KitInput::Mouse(button) => mouse_button_side(button),
            KitInput::Wheel(_) => Some(PawSide::Right),
            KitInput::Gamepad(button) => Some(gamepad_button_side(button)),
        }
    }

    /// The pose for the currently pressed inputs.
    pub fn resolve_pose(&self, size: KeyboardSize, pressed: &BTreeSet<KitInput>) -> Pose {
        let mut left = false;
        let mut right = false;
        for input in pressed {
            match self.side_for_input(*input, size) {
                Some(PawSide::Left) => left = true,
                Some(PawSide::Right) => right = true,
                None => {}
            }
        }
        Pose::from_sides(left, right)
    }
}

/// The paw a mouse button moves. Only the left button moves the left paw;
/// the right button, wheel click, wheel and the two thumb buttons belong to the
/// mouse hand on the right.
pub fn mouse_button_side(button: MouseButton) -> Option<PawSide> {
    match button {
        MouseButton::Left => Some(PawSide::Left),
        MouseButton::Right | MouseButton::Middle | MouseButton::Back | MouseButton::Forward => {
            Some(PawSide::Right)
        }
        MouseButton::Other(_) => None,
    }
}

/// The paw a gamepad button moves: the left physical cluster is the left paw
/// and the face buttons and right cluster are the right paw.
pub fn gamepad_button_side(button: GamepadButton) -> PawSide {
    match button {
        GamepadButton::DpadUp
        | GamepadButton::DpadDown
        | GamepadButton::DpadLeft
        | GamepadButton::DpadRight
        | GamepadButton::LeftShoulder
        | GamepadButton::LeftTrigger
        | GamepadButton::LeftStick
        | GamepadButton::Select => PawSide::Left,
        GamepadButton::South
        | GamepadButton::East
        | GamepadButton::West
        | GamepadButton::North
        | GamepadButton::RightShoulder
        | GamepadButton::RightTrigger
        | GamepadButton::RightStick
        | GamepadButton::Start => PawSide::Right,
    }
}
