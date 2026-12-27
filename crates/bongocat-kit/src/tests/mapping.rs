use crate::*;
use bongocat_input::{GamepadButton, MouseButton};
use std::collections::{BTreeMap, BTreeSet};

fn pressed(inputs: &[KitInput]) -> BTreeSet<KitInput> {
    inputs.iter().copied().collect()
}

#[test]
fn default_split_sends_the_left_half_to_the_left_paw_and_wasd_to_the_left() {
    let mapping = KeyMapping::default();
    assert_eq!(mapping.split_x_percent, 50);
    assert!(mapping.pin_wasd_left);
    for key in [
        KeyCode::KeyW,
        KeyCode::KeyA,
        KeyCode::KeyS,
        KeyCode::KeyD,
        KeyCode::KeyQ,
        KeyCode::KeyF,
        KeyCode::KeyY,
        KeyCode::KeyH,
        KeyCode::Space,
    ] {
        assert_eq!(
            mapping.side_for_key(key, KeyboardSize::Sixty),
            PawSide::Left,
            "{key}"
        );
    }
    for key in [
        KeyCode::KeyP,
        KeyCode::KeyU,
        KeyCode::KeyJ,
        KeyCode::KeyL,
        KeyCode::Enter,
        KeyCode::Backspace,
    ] {
        assert_eq!(
            mapping.side_for_key(key, KeyboardSize::Sixty),
            PawSide::Right,
            "{key}"
        );
    }
    // A key whose center sits exactly on the line counts as right.
    assert_eq!(KeyCode::KeyU.label(), "U");
    let mapping = KeyMapping::default();
    assert_eq!(
        mapping.side_for_key(KeyCode::KeyU, KeyboardSize::SeventyFive),
        PawSide::Right
    );
}

#[test]
fn moving_the_split_line_changes_sides_but_not_pinned_wasd() {
    let mapping = KeyMapping {
        split_x_percent: 30,
        ..KeyMapping::default()
    };
    mapping.validate().unwrap();
    assert_eq!(
        mapping.side_for_key(KeyCode::KeyE, KeyboardSize::Sixty),
        PawSide::Left
    );
    assert_eq!(
        mapping.side_for_key(KeyCode::KeyR, KeyboardSize::Sixty),
        PawSide::Right
    );
    assert_eq!(
        mapping.side_for_key(KeyCode::KeyD, KeyboardSize::Sixty),
        PawSide::Left
    );
    let unpinned = KeyMapping {
        split_x_percent: 20,
        pin_wasd_left: false,
        overrides: BTreeMap::new(),
    };
    unpinned.validate().unwrap();
    assert_eq!(
        unpinned.side_for_key(KeyCode::KeyA, KeyboardSize::Sixty),
        PawSide::Left
    );
    assert_eq!(
        unpinned.side_for_key(KeyCode::KeyD, KeyboardSize::Sixty),
        PawSide::Right
    );
    assert_eq!(
        unpinned.side_for_key(KeyCode::KeyW, KeyboardSize::Sixty),
        PawSide::Right
    );
}

#[test]
fn key_overrides_win_over_split_and_wasd_pin_and_round_trip_in_json() {
    let mapping = KeyMapping {
        split_x_percent: 50,
        pin_wasd_left: true,
        overrides: BTreeMap::from([
            (KeyCode::KeyW, PawSide::Right),
            (KeyCode::KeyP, PawSide::Left),
        ]),
    };
    mapping.validate().unwrap();
    assert_eq!(
        mapping.side_for_key(KeyCode::KeyW, KeyboardSize::Sixty),
        PawSide::Right
    );
    assert_eq!(
        mapping.side_for_key(KeyCode::KeyP, KeyboardSize::Sixty),
        PawSide::Left
    );
    let json = serde_json::to_value(&mapping).unwrap();
    assert_eq!(json["overrides"]["KeyW"], "right");
    assert_eq!(json["overrides"]["KeyP"], "left");
    let parsed: KeyMapping = serde_json::from_value(json).unwrap();
    assert_eq!(parsed, mapping);
}

#[test]
fn keys_outside_the_active_template_use_their_full_keyboard_side() {
    let mapping = KeyMapping {
        split_x_percent: 90,
        ..KeyMapping::default()
    };
    assert_eq!(
        mapping.side_for_key(KeyCode::F5, KeyboardSize::Sixty),
        PawSide::Left
    );
    assert_eq!(
        mapping.side_for_key(KeyCode::F9, KeyboardSize::Sixty),
        PawSide::Right
    );
    assert_eq!(
        mapping.side_for_key(KeyCode::Insert, KeyboardSize::Sixty),
        PawSide::Right
    );
    assert_eq!(
        mapping.side_for_key(KeyCode::Kp0, KeyboardSize::Sixty),
        PawSide::Right
    );
    assert!(mapping.overrides.is_empty());
}

#[test]
fn split_line_is_bounded() {
    for bad in [9, 91] {
        let error = KeyMapping {
            split_x_percent: bad,
            ..KeyMapping::default()
        }
        .validate()
        .unwrap_err();
        assert_eq!(error.code, KitDiagnostic::KitFieldOutOfRange);
    }
    for good in [MINIMUM_SPLIT_X_PERCENT, MAXIMUM_SPLIT_X_PERCENT] {
        KeyMapping {
            split_x_percent: good,
            ..KeyMapping::default()
        }
        .validate()
        .unwrap();
    }
}

#[test]
fn mouse_and_gamepad_sides_follow_the_physical_hand() {
    assert_eq!(mouse_button_side(MouseButton::Left), Some(PawSide::Left));
    for button in [
        MouseButton::Right,
        MouseButton::Middle,
        MouseButton::Back,
        MouseButton::Forward,
    ] {
        assert_eq!(
            mouse_button_side(button),
            Some(PawSide::Right),
            "{button:?}"
        );
    }
    assert_eq!(mouse_button_side(MouseButton::Other(3)), None);
    let left = [
        GamepadButton::DpadUp,
        GamepadButton::DpadDown,
        GamepadButton::DpadLeft,
        GamepadButton::DpadRight,
        GamepadButton::LeftShoulder,
        GamepadButton::LeftTrigger,
        GamepadButton::LeftStick,
        GamepadButton::Select,
    ];
    let right = [
        GamepadButton::South,
        GamepadButton::East,
        GamepadButton::West,
        GamepadButton::North,
        GamepadButton::RightShoulder,
        GamepadButton::RightTrigger,
        GamepadButton::RightStick,
        GamepadButton::Start,
    ];
    for button in left {
        assert_eq!(gamepad_button_side(button), PawSide::Left, "{button:?}");
    }
    for button in right {
        assert_eq!(gamepad_button_side(button), PawSide::Right, "{button:?}");
    }
    let mut mapped: Vec<GamepadButton> = left.into_iter().chain(right).collect();
    mapped.sort();
    mapped.dedup();
    let mut expected = GamepadButton::ALL.to_vec();
    expected.sort();
    assert_eq!(mapped, expected);
}

#[test]
fn pressed_inputs_select_idle_left_right_and_both_poses() {
    let mapping = KeyMapping::default();
    let size = KeyboardSize::Sixty;
    assert_eq!(mapping.resolve_pose(size, &BTreeSet::new()), Pose::Idle);
    assert_eq!(
        mapping.resolve_pose(size, &pressed(&[KitInput::Key(KeyCode::KeyW)])),
        Pose::LeftPaw
    );
    assert_eq!(
        mapping.resolve_pose(size, &pressed(&[KitInput::Key(KeyCode::KeyP)])),
        Pose::RightPaw
    );
    assert_eq!(
        mapping.resolve_pose(
            size,
            &pressed(&[KitInput::Key(KeyCode::KeyW), KitInput::Key(KeyCode::KeyP)])
        ),
        Pose::BothPaws
    );
    assert_eq!(
        mapping.resolve_pose(
            size,
            &pressed(&[KitInput::Key(KeyCode::KeyW), KitInput::Key(KeyCode::KeyA)])
        ),
        Pose::LeftPaw
    );
    assert_eq!(
        mapping.resolve_pose(size, &pressed(&[KitInput::Mouse(MouseButton::Left)])),
        Pose::LeftPaw
    );
    assert_eq!(
        mapping.resolve_pose(
            size,
            &pressed(&[
                KitInput::Key(KeyCode::KeyW),
                KitInput::Mouse(MouseButton::Right)
            ])
        ),
        Pose::BothPaws
    );
    assert_eq!(
        mapping.resolve_pose(size, &pressed(&[KitInput::Wheel(WheelDirection::Up)])),
        Pose::RightPaw
    );
    assert_eq!(
        mapping.resolve_pose(size, &pressed(&[KitInput::Gamepad(GamepadButton::South)])),
        Pose::RightPaw
    );
    assert_eq!(
        mapping.resolve_pose(
            size,
            &pressed(&[
                KitInput::Gamepad(GamepadButton::DpadUp),
                KitInput::Gamepad(GamepadButton::South)
            ])
        ),
        Pose::BothPaws
    );
    assert_eq!(
        mapping.resolve_pose(size, &pressed(&[KitInput::Mouse(MouseButton::Other(7))])),
        Pose::Idle
    );
    let poses = PoseSet::required("a.png", "b.png", "c.png", "d.png");
    assert_eq!(Pose::from_sides(true, false).name(), "left_paw");
    assert_eq!(Pose::BothPaws.reference(&poses), Some("d.png"));
    assert_eq!(Pose::Idle.role(), PoseRole::Idle);
}
