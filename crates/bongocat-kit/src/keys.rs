//! Keyboard keys a kit template can draw, and the paw side a key belongs to.
//!
//! The names are the same key-image vocabulary the Live2D models use
//! (`bongocat-live2d-render::key_name_candidates`), so a key that has an image
//! in a model and a zone in a kit is called the same thing in both. HID usage is
//! the identity the runtime receives, so the mapping from name to usage lives in
//! one table and a test pins that the 104 keys of a full keyboard appear exactly
//! once.

use bongocat_input::PhysicalKey;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

macro_rules! define_key_codes {
    ($($variant:ident => ($usage:literal, $name:literal, $label:literal)),* $(,)?) => {
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        pub enum KeyCode {
            $($variant),*
        }

        impl KeyCode {
            /// Every key a full-size keyboard template draws, in HID order.
            pub const ALL: &'static [Self] = &[$(Self::$variant),*];

            pub const fn hid_usage(self) -> u16 {
                match self {
                    $(Self::$variant => $usage),*
                }
            }

            /// The stable name used in `kit.json` and in archive paths.
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name),*
                }
            }

            /// The short caption drawn on the keycap.
            pub const fn label(self) -> &'static str {
                match self {
                    $(Self::$variant => $label),*
                }
            }

            pub fn from_name(name: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|key| key.name() == name)
            }

            /// The key a HID usage names, if the templates draw it.
            pub fn from_hid_usage(usage: u16) -> Option<Self> {
                Self::ALL
                    .iter()
                    .copied()
                    .find(|key| key.hid_usage() == usage)
            }

            pub const fn physical_key(self) -> PhysicalKey {
                PhysicalKey::from_hid_usage(self.hid_usage())
            }
        }
    };
}

define_key_codes! {
    KeyA => (0x04, "KeyA", "A"),
    KeyB => (0x05, "KeyB", "B"),
    KeyC => (0x06, "KeyC", "C"),
    KeyD => (0x07, "KeyD", "D"),
    KeyE => (0x08, "KeyE", "E"),
    KeyF => (0x09, "KeyF", "F"),
    KeyG => (0x0a, "KeyG", "G"),
    KeyH => (0x0b, "KeyH", "H"),
    KeyI => (0x0c, "KeyI", "I"),
    KeyJ => (0x0d, "KeyJ", "J"),
    KeyK => (0x0e, "KeyK", "K"),
    KeyL => (0x0f, "KeyL", "L"),
    KeyM => (0x10, "KeyM", "M"),
    KeyN => (0x11, "KeyN", "N"),
    KeyO => (0x12, "KeyO", "O"),
    KeyP => (0x13, "KeyP", "P"),
    KeyQ => (0x14, "KeyQ", "Q"),
    KeyR => (0x15, "KeyR", "R"),
    KeyS => (0x16, "KeyS", "S"),
    KeyT => (0x17, "KeyT", "T"),
    KeyU => (0x18, "KeyU", "U"),
    KeyV => (0x19, "KeyV", "V"),
    KeyW => (0x1a, "KeyW", "W"),
    KeyX => (0x1b, "KeyX", "X"),
    KeyY => (0x1c, "KeyY", "Y"),
    KeyZ => (0x1d, "KeyZ", "Z"),
    Num1 => (0x1e, "Num1", "1"),
    Num2 => (0x1f, "Num2", "2"),
    Num3 => (0x20, "Num3", "3"),
    Num4 => (0x21, "Num4", "4"),
    Num5 => (0x22, "Num5", "5"),
    Num6 => (0x23, "Num6", "6"),
    Num7 => (0x24, "Num7", "7"),
    Num8 => (0x25, "Num8", "8"),
    Num9 => (0x26, "Num9", "9"),
    Num0 => (0x27, "Num0", "0"),
    Enter => (0x28, "Enter", "Enter"),
    Escape => (0x29, "Escape", "Esc"),
    Backspace => (0x2a, "Backspace", "Bksp"),
    Tab => (0x2b, "Tab", "Tab"),
    Space => (0x2c, "Space", "Space"),
    Minus => (0x2d, "Minus", "-"),
    Equal => (0x2e, "Equal", "="),
    LeftBracket => (0x2f, "LeftBracket", "["),
    RightBracket => (0x30, "RightBracket", "]"),
    BackSlash => (0x31, "BackSlash", "\\"),
    SemiColon => (0x33, "SemiColon", ";"),
    Quote => (0x34, "Quote", "'"),
    BackQuote => (0x35, "BackQuote", "`"),
    Comma => (0x36, "Comma", ","),
    Dot => (0x37, "Dot", "."),
    Slash => (0x38, "Slash", "/"),
    CapsLock => (0x39, "CapsLock", "Caps"),
    F1 => (0x3a, "F1", "F1"),
    F2 => (0x3b, "F2", "F2"),
    F3 => (0x3c, "F3", "F3"),
    F4 => (0x3d, "F4", "F4"),
    F5 => (0x3e, "F5", "F5"),
    F6 => (0x3f, "F6", "F6"),
    F7 => (0x40, "F7", "F7"),
    F8 => (0x41, "F8", "F8"),
    F9 => (0x42, "F9", "F9"),
    F10 => (0x43, "F10", "F10"),
    F11 => (0x44, "F11", "F11"),
    F12 => (0x45, "F12", "F12"),
    PrintScreen => (0x46, "PrintScreen", "PrtSc"),
    ScrollLock => (0x47, "ScrollLock", "ScrLk"),
    Pause => (0x48, "Pause", "Pause"),
    Insert => (0x49, "Insert", "Ins"),
    Home => (0x4a, "Home", "Home"),
    PageUp => (0x4b, "PageUp", "PgUp"),
    Delete => (0x4c, "Delete", "Del"),
    End => (0x4d, "End", "End"),
    PageDown => (0x4e, "PageDown", "PgDn"),
    RightArrow => (0x4f, "RightArrow", "→"),
    LeftArrow => (0x50, "LeftArrow", "←"),
    DownArrow => (0x51, "DownArrow", "↓"),
    UpArrow => (0x52, "UpArrow", "↑"),
    NumLock => (0x53, "NumLock", "Num"),
    KpDivide => (0x54, "KpDivide", "/"),
    KpMultiply => (0x55, "KpMultiply", "*"),
    KpMinus => (0x56, "KpMinus", "-"),
    KpPlus => (0x57, "KpPlus", "+"),
    KpEnter => (0x58, "KpEnter", "Enter"),
    Kp1 => (0x59, "Kp1", "1"),
    Kp2 => (0x5a, "Kp2", "2"),
    Kp3 => (0x5b, "Kp3", "3"),
    Kp4 => (0x5c, "Kp4", "4"),
    Kp5 => (0x5d, "Kp5", "5"),
    Kp6 => (0x5e, "Kp6", "6"),
    Kp7 => (0x5f, "Kp7", "7"),
    Kp8 => (0x60, "Kp8", "8"),
    Kp9 => (0x61, "Kp9", "9"),
    Kp0 => (0x62, "Kp0", "0"),
    KpDecimal => (0x63, "KpDecimal", "."),
    Apps => (0x65, "Apps", "Menu"),
    ControlLeft => (0xe0, "ControlLeft", "Ctrl"),
    ShiftLeft => (0xe1, "ShiftLeft", "Shift"),
    AltLeft => (0xe2, "AltLeft", "Alt"),
    MetaLeft => (0xe3, "MetaLeft", "Win"),
    ControlRight => (0xe4, "ControlRight", "Ctrl"),
    ShiftRight => (0xe5, "ShiftRight", "Shift"),
    AltRight => (0xe6, "AltRight", "Alt"),
    MetaRight => (0xe7, "MetaRight", "Win"),
}

impl fmt::Display for KeyCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

impl Serialize for KeyCode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for KeyCode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Self::from_name(&name)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown key name `{name}`")))
    }
}

/// Which paw a pressed control moves.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PawSide {
    Left,
    Right,
}

/// The movement keys pinned to the left paw by default.
pub const WASD_KEYS: [KeyCode; 4] = [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD];
