//! Keyboard and mouse templates: fixed zones that every kit shares.
//!
//! The keyboard is defined in key units: one letter key is 1 by 1, a row is one
//! unit tall, and widths are the usual 1.25, 1.5, 1.75, 2, 2.25 and 2.75
//! fractions. Five sizes are built here: 60%, 65%, 75%, tenkeyless and full.
//! The layout is a product template, not a copy of any one vendor's board, and
//! tests pin its invariants: every key of the full layout appears once in
//! [`KeyCode::ALL`], no two key cells overlap, and every cell stays inside the
//! template bounds.
//!
//! The mouse is one fixed template of five non-overlapping zones: left button,
//! right button, wheel, back and forward. A creator's own keyboard or mouse
//! picture is drawn underneath these zones and never moves them; the product
//! always draws the glow and key zones on top, which is what keeps per-key
//! feedback exact.

use bongocat_input::MouseButton;
use serde::{Deserialize, Serialize};

use crate::error::KitError;
use crate::geometry::{NormalizedRect, Placement};
use crate::keys::KeyCode;
use crate::keys::KeyCode::{
    AltLeft, AltRight, Apps, BackQuote, BackSlash, Backspace, CapsLock, Comma, ControlLeft,
    ControlRight, Delete, Dot, DownArrow, End, Enter, Equal, Escape, F1, F2, F3, F4, F5, F6, F7,
    F8, F9, F10, F11, F12, Home, Insert, KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI,
    KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY,
    KeyZ, Kp0, Kp1, Kp2, Kp3, Kp4, Kp5, Kp6, Kp7, Kp8, Kp9, KpDecimal, KpDivide, KpEnter, KpMinus,
    KpMultiply, KpPlus, LeftArrow, LeftBracket, MetaLeft, MetaRight, Minus, Num0, Num1, Num2, Num3,
    Num4, Num5, Num6, Num7, Num8, Num9, NumLock, PageDown, PageUp, Pause, PrintScreen, Quote,
    RightArrow, RightBracket, ScrollLock, SemiColon, ShiftLeft, ShiftRight, Slash, Space, Tab,
    UpArrow,
};
use crate::reference::validate_png_reference;

/// The keys a "gaming cluster" view shows: WASD with the game-modifier keys
/// beside them. The plan describes this as the WASD area plus Space, Shift and
/// Ctrl, and the mouse stays where the mouse placement puts it.
pub const GAMING_CLUSTER_KEYS: [KeyCode; 7] =
    [KeyW, KeyA, KeyS, KeyD, ShiftLeft, ControlLeft, Space];

/// Width over height of the fixed mouse template.
pub const MOUSE_TEMPLATE_ASPECT_RATIO: f32 = 100.0 / 140.0;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub enum KeyboardSize {
    #[serde(rename = "60")]
    Sixty,
    #[serde(rename = "65")]
    SixtyFive,
    #[serde(rename = "75")]
    SeventyFive,
    #[serde(rename = "tkl")]
    Tenkeyless,
    #[serde(rename = "full")]
    Full,
}

impl KeyboardSize {
    pub const ALL: [Self; 5] = [
        Self::Sixty,
        Self::SixtyFive,
        Self::SeventyFive,
        Self::Tenkeyless,
        Self::Full,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Sixty => "60",
            Self::SixtyFive => "65",
            Self::SeventyFive => "75",
            Self::Tenkeyless => "tkl",
            Self::Full => "full",
        }
    }

    /// Whether the template contains a function row at all.
    ///
    /// The 60% and 65% templates do not draw one, so turning
    /// `show_function_row` on for them changes nothing rather than inventing a
    /// row the size does not have.
    pub const fn supports_function_row(self) -> bool {
        matches!(self, Self::SeventyFive | Self::Tenkeyless | Self::Full)
    }

    /// Template width in key units.
    pub const fn unit_width(self) -> f32 {
        match self {
            Self::Sixty => 15.0,
            Self::SixtyFive | Self::SeventyFive => 16.0,
            Self::Tenkeyless => 18.25,
            Self::Full => 22.5,
        }
    }

    /// Template height in key units.
    pub const fn unit_height(self) -> f32 {
        if self.supports_function_row() {
            6.0
        } else {
            5.0
        }
    }
}

/// Which row toggle a key belongs to.
///
/// Only the function row and the main number row can be switched off. Every
/// other key — navigation cluster, arrows, numpad and modifiers — is `Main`,
/// so hiding the number row never hides the numpad it sits beside.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum KeyRow {
    Function,
    Number,
    Main,
}

impl KeyRow {
    fn is_function(self) -> bool {
        matches!(self, Self::Function)
    }

    fn is_number(self) -> bool {
        matches!(self, Self::Number)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyPlacement {
    pub key: KeyCode,
    pub(crate) row: KeyRow,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// A readable keyboard layout: size, which rows are shown, an optional picture
/// of the creator's own keyboard, and where the layer sits on the canvas.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyboardLayout {
    pub visible: bool,
    pub size: KeyboardSize,
    pub show_function_row: bool,
    pub show_number_row: bool,
    pub gaming_cluster: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_picture: Option<String>,
    pub placement: Placement,
}

impl Default for KeyboardLayout {
    fn default() -> Self {
        Self {
            visible: true,
            size: KeyboardSize::Sixty,
            show_function_row: false,
            show_number_row: true,
            gaming_cluster: false,
            custom_picture: None,
            placement: Placement::new(5, 48, 78),
        }
    }
}

impl KeyboardLayout {
    pub fn validate(&self) -> Result<(), KitError> {
        self.placement.validate("input.keyboard.placement")?;
        if let Some(picture) = &self.custom_picture {
            validate_png_reference(picture)?;
        }
        Ok(())
    }

    pub const fn supports_function_row(&self) -> bool {
        self.size.supports_function_row()
    }

    fn shows(&self, placement: &KeyPlacement) -> bool {
        if self.gaming_cluster {
            return GAMING_CLUSTER_KEYS.contains(&placement.key);
        }
        if placement.row.is_function() && !self.show_function_row {
            return false;
        }
        if placement.row.is_number() && !self.show_number_row {
            return false;
        }
        true
    }
}

/// One visible key zone, normalized to the keyboard board rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyZone {
    pub key: KeyCode,
    pub label: &'static str,
    pub rect: NormalizedRect,
}

/// The visible key zones of a [`KeyboardLayout`], ready for drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyboardGeometry {
    pub size: KeyboardSize,
    pub width_units: f32,
    pub height_units: f32,
    pub aspect_ratio: f32,
    zones: Vec<KeyZone>,
}

impl KeyboardGeometry {
    pub fn from_layout(layout: &KeyboardLayout) -> Self {
        let placements = full_placements(layout.size);
        let visible: Vec<&KeyPlacement> = placements
            .iter()
            .filter(|placement| layout.shows(placement))
            .collect();
        let Some(first) = visible.first() else {
            return Self {
                size: layout.size,
                width_units: 0.0,
                height_units: 0.0,
                aspect_ratio: 1.0,
                zones: Vec::new(),
            };
        };
        // A size's template box is fixed, whatever rows are hidden: a picture
        // of a real keyboard stays aligned, and toggling a row never moves the
        // other keys or changes the aspect ratio. The gaming cluster is its
        // own small view, so it frames only the keys it shows.
        let (min_x, min_y, width_units, height_units) = if layout.gaming_cluster {
            let mut min_x = first.x;
            let mut max_x = first.x + first.width;
            let mut min_y = first.y;
            let mut max_y = first.y + first.height;
            for placement in &visible {
                min_x = min_x.min(placement.x);
                max_x = max_x.max(placement.x + placement.width);
                min_y = min_y.min(placement.y);
                max_y = max_y.max(placement.y + placement.height);
            }
            (min_x, min_y, max_x - min_x, max_y - min_y)
        } else {
            (
                0.0,
                0.0,
                layout.size.unit_width(),
                layout.size.unit_height(),
            )
        };
        let zones = visible
            .iter()
            .map(|placement| KeyZone {
                key: placement.key,
                label: placement.key.label(),
                rect: NormalizedRect::new(
                    (placement.x - min_x) / width_units,
                    (placement.y - min_y) / height_units,
                    placement.width / width_units,
                    placement.height / height_units,
                ),
            })
            .collect();
        Self {
            size: layout.size,
            width_units,
            height_units,
            aspect_ratio: width_units / height_units,
            zones,
        }
    }

    pub fn zones(&self) -> &[KeyZone] {
        &self.zones
    }

    pub fn zone_for(&self, key: KeyCode) -> Option<&KeyZone> {
        self.zones.iter().find(|zone| zone.key == key)
    }

    pub fn keys(&self) -> impl Iterator<Item = KeyCode> + '_ {
        self.zones.iter().map(|zone| zone.key)
    }
}

/// Where a key's center sits horizontally on a template, in percent of the
/// template width. `None` when the template does not draw that key.
pub(crate) fn key_center_percent(size: KeyboardSize, key: KeyCode) -> Option<f32> {
    full_placements(size)
        .into_iter()
        .find(|placement| placement.key == key)
        .map(|placement| (placement.x + placement.width / 2.0) / size.unit_width() * 100.0)
}

struct Row {
    y: f32,
    row: KeyRow,
    x: f32,
    placements: Vec<KeyPlacement>,
}

impl Row {
    fn new(y: f32, row: KeyRow) -> Self {
        Self {
            y,
            row,
            x: 0.0,
            placements: Vec::new(),
        }
    }

    fn key(mut self, key: KeyCode, width: f32) -> Self {
        let row = self.row;
        self = self.key_as(key, width, row);
        self
    }

    fn key_as(mut self, key: KeyCode, width: f32, row: KeyRow) -> Self {
        self.placements.push(KeyPlacement {
            key,
            row,
            x: self.x,
            y: self.y,
            width,
            height: 1.0,
        });
        self.x += width;
        self
    }

    fn keys(mut self, keys: &[KeyCode], width: f32) -> Self {
        for &key in keys {
            self = self.key(key, width);
        }
        self
    }

    fn gap(mut self, width: f32) -> Self {
        self.x += width;
        self
    }

    fn finish(self, out: &mut Vec<KeyPlacement>) {
        out.extend(self.placements);
    }
}

const LETTER_ROW_Q: [KeyCode; 10] = [KeyQ, KeyW, KeyE, KeyR, KeyT, KeyY, KeyU, KeyI, KeyO, KeyP];
const LETTER_ROW_A: [KeyCode; 9] = [KeyA, KeyS, KeyD, KeyF, KeyG, KeyH, KeyJ, KeyK, KeyL];
const LETTER_ROW_Z: [KeyCode; 7] = [KeyZ, KeyX, KeyC, KeyV, KeyB, KeyN, KeyM];
const NUMBER_ROW: [KeyCode; 10] = [Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9, Num0];
const FUNCTION_ROW: [KeyCode; 12] = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];

/// The complete, unfiltered template of `size`, in key units.
pub(crate) fn full_placements(size: KeyboardSize) -> Vec<KeyPlacement> {
    let mut out = Vec::new();
    let function_row = size.supports_function_row();
    let main_top = if function_row { 1.0 } else { 0.0 };

    if function_row {
        let mut row = Row::new(0.0, KeyRow::Function)
            .key(Escape, 1.0)
            .gap(1.0)
            .keys(&FUNCTION_ROW[0..4], 1.0)
            .gap(0.5)
            .keys(&FUNCTION_ROW[4..8], 1.0)
            .gap(0.5)
            .keys(&FUNCTION_ROW[8..12], 1.0);
        row = match size {
            KeyboardSize::SeventyFive => row.key(Delete, 1.0),
            KeyboardSize::Tenkeyless | KeyboardSize::Full => row
                .gap(0.25)
                .key(PrintScreen, 1.0)
                .key(ScrollLock, 1.0)
                .key(Pause, 1.0),
            KeyboardSize::Sixty | KeyboardSize::SixtyFive => row,
        };
        row.finish(&mut out);
    }

    let mut row = Row::new(main_top, KeyRow::Number)
        .key(BackQuote, 1.0)
        .keys(&NUMBER_ROW, 1.0)
        .key(Minus, 1.0)
        .key(Equal, 1.0)
        .key(Backspace, 2.0);
    row = match size {
        KeyboardSize::SixtyFive => row.key_as(Delete, 1.0, KeyRow::Main),
        KeyboardSize::SeventyFive => row.key_as(Home, 1.0, KeyRow::Main),
        KeyboardSize::Tenkeyless | KeyboardSize::Full => row
            .gap(0.25)
            .key_as(Insert, 1.0, KeyRow::Main)
            .key_as(Home, 1.0, KeyRow::Main)
            .key_as(PageUp, 1.0, KeyRow::Main),
        KeyboardSize::Sixty => row,
    };
    if size == KeyboardSize::Full {
        row = row
            .gap(0.25)
            .key_as(NumLock, 1.0, KeyRow::Main)
            .key_as(KpDivide, 1.0, KeyRow::Main)
            .key_as(KpMultiply, 1.0, KeyRow::Main)
            .key_as(KpMinus, 1.0, KeyRow::Main);
    }
    row.finish(&mut out);

    let mut row = Row::new(main_top + 1.0, KeyRow::Main)
        .key(Tab, 1.5)
        .keys(&LETTER_ROW_Q, 1.0)
        .key(LeftBracket, 1.0)
        .key(RightBracket, 1.0)
        .key(BackSlash, 1.5);
    row = match size {
        KeyboardSize::SixtyFive | KeyboardSize::SeventyFive => row.key(PageUp, 1.0),
        KeyboardSize::Tenkeyless | KeyboardSize::Full => row
            .gap(0.25)
            .key(Delete, 1.0)
            .key(End, 1.0)
            .key(PageDown, 1.0),
        KeyboardSize::Sixty => row,
    };
    if size == KeyboardSize::Full {
        row = row.gap(0.25).key(Kp7, 1.0).key(Kp8, 1.0).key(Kp9, 1.0);
    }
    row.finish(&mut out);

    let mut row = Row::new(main_top + 2.0, KeyRow::Main)
        .key(CapsLock, 1.75)
        .keys(&LETTER_ROW_A, 1.0)
        .key(SemiColon, 1.0)
        .key(Quote, 1.0)
        .key(Enter, 2.25);
    row = match size {
        KeyboardSize::SixtyFive | KeyboardSize::SeventyFive => row.key(PageDown, 1.0),
        KeyboardSize::Full => row.gap(3.5).key(Kp4, 1.0).key(Kp5, 1.0).key(Kp6, 1.0),
        KeyboardSize::Sixty | KeyboardSize::Tenkeyless => row,
    };
    row.finish(&mut out);

    let shift_right_width = match size {
        KeyboardSize::SixtyFive | KeyboardSize::SeventyFive => 1.75,
        KeyboardSize::Sixty | KeyboardSize::Tenkeyless | KeyboardSize::Full => 2.75,
    };
    let mut row = Row::new(main_top + 3.0, KeyRow::Main)
        .key(ShiftLeft, 2.25)
        .keys(&LETTER_ROW_Z, 1.0)
        .key(Comma, 1.0)
        .key(Dot, 1.0)
        .key(Slash, 1.0)
        .key(ShiftRight, shift_right_width);
    row = match size {
        KeyboardSize::SixtyFive => row.key(UpArrow, 1.0),
        KeyboardSize::SeventyFive => row.key(UpArrow, 1.0).key(End, 1.0),
        KeyboardSize::Tenkeyless | KeyboardSize::Full => row.gap(1.25).key(UpArrow, 1.0),
        KeyboardSize::Sixty => row,
    };
    if size == KeyboardSize::Full {
        row = row.gap(1.25).key(Kp1, 1.0).key(Kp2, 1.0).key(Kp3, 1.0);
    }
    row.finish(&mut out);

    let mut row = Row::new(main_top + 4.0, KeyRow::Main)
        .key(ControlLeft, 1.25)
        .key(MetaLeft, 1.25)
        .key(AltLeft, 1.25)
        .key(Space, 6.25);
    row = match size {
        KeyboardSize::Sixty => row
            .key(AltRight, 1.25)
            .key(MetaRight, 1.25)
            .key(Apps, 1.25)
            .key(ControlRight, 1.25),
        KeyboardSize::SixtyFive | KeyboardSize::SeventyFive => row
            .key(AltRight, 1.0)
            .key(MetaRight, 1.0)
            .key(ControlRight, 1.0)
            .key(LeftArrow, 1.0)
            .key(DownArrow, 1.0)
            .key(RightArrow, 1.0),
        KeyboardSize::Tenkeyless | KeyboardSize::Full => row
            .key(AltRight, 1.25)
            .key(MetaRight, 1.25)
            .key(Apps, 1.25)
            .key(ControlRight, 1.25)
            .gap(0.25)
            .key(LeftArrow, 1.0)
            .key(DownArrow, 1.0)
            .key(RightArrow, 1.0),
    };
    if size == KeyboardSize::Full {
        row = row.gap(0.25).key(Kp0, 2.0).key(KpDecimal, 1.0);
    }
    row.finish(&mut out);

    if size == KeyboardSize::Full {
        out.push(KeyPlacement {
            key: KpPlus,
            row: KeyRow::Main,
            x: 21.5,
            y: main_top + 1.0,
            width: 1.0,
            height: 2.0,
        });
        out.push(KeyPlacement {
            key: KpEnter,
            row: KeyRow::Main,
            x: 21.5,
            y: main_top + 3.0,
            width: 1.0,
            height: 2.0,
        });
    }
    out
}

/// One zone of the fixed mouse template.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum MouseZone {
    Left,
    Right,
    Wheel,
    Back,
    Forward,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MouseZoneRect {
    pub zone: MouseZone,
    pub rect: NormalizedRect,
}

/// The five mouse zones, normalized to the mouse template rectangle.
///
/// The zones do not overlap: the wheel sits between the two main buttons
/// rather than on top of them, so a glow for one action never lights two.
pub fn mouse_template() -> [MouseZoneRect; 5] {
    [
        MouseZoneRect {
            zone: MouseZone::Left,
            rect: NormalizedRect::new(0.06, 0.04, 0.35, 0.38),
        },
        MouseZoneRect {
            zone: MouseZone::Right,
            rect: NormalizedRect::new(0.59, 0.04, 0.35, 0.38),
        },
        MouseZoneRect {
            zone: MouseZone::Wheel,
            rect: NormalizedRect::new(0.42, 0.04, 0.16, 0.28),
        },
        MouseZoneRect {
            zone: MouseZone::Back,
            rect: NormalizedRect::new(0.02, 0.46, 0.16, 0.14),
        },
        MouseZoneRect {
            zone: MouseZone::Forward,
            rect: NormalizedRect::new(0.02, 0.62, 0.16, 0.14),
        },
    ]
}

/// The template zone a mouse button lights, if the template draws it.
pub fn mouse_zone_for_button(button: MouseButton) -> Option<MouseZone> {
    match button {
        MouseButton::Left => Some(MouseZone::Left),
        MouseButton::Right => Some(MouseZone::Right),
        MouseButton::Middle => Some(MouseZone::Wheel),
        MouseButton::Back => Some(MouseZone::Back),
        MouseButton::Forward => Some(MouseZone::Forward),
        MouseButton::Other(_) => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MouseLayout {
    pub visible: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_picture: Option<String>,
    pub placement: Placement,
}

impl Default for MouseLayout {
    fn default() -> Self {
        Self {
            visible: true,
            custom_picture: None,
            placement: Placement::new(84, 56, 13),
        }
    }
}

impl MouseLayout {
    pub fn validate(&self) -> Result<(), KitError> {
        self.placement.validate("input.mouse.placement")?;
        if let Some(picture) = &self.custom_picture {
            validate_png_reference(picture)?;
        }
        Ok(())
    }
}
