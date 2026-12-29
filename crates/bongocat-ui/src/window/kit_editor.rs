//! The Picture kits editor: the style, layout and paw-split controls.
//!
//! The page draws the editor controls from the active kit snapshot. Every
//! control change becomes one typed patch in [`SettingsKitEdit`] and travels
//! through the settings worker like the import and preview commands. The view
//! keeps an optimistic [`SettingsKitEditor`] draft and one pending patch while
//! a command is in flight, so a slider drag updates the controls at once and
//! only one edit command is out at a time:
//!
//! - a slider or color picker change waits for a short quiet period, so a drag
//!   does not send a command and write the kit archive on every pixel;
//! - a slider release, a switch, a button or an export flushes at once;
//! - a refused edit drops the optimistic draft, reports the error through the
//!   shared notification and puts the controls back on the accepted snapshot.

use super::kit_actions::kit_source_picker_error;
use super::*;
use gpui_kit::AnyElement;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::color_picker::{ColorPicker, ColorPickerState};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState, SliderValue};

/// One numeric control of the kit editor.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum KitSliderKind {
    GlowStrength,
    KeyGap,
    CornerRoundness,
    Opacity,
    Size,
    KeyboardX,
    KeyboardY,
    KeyboardWidth,
    MouseX,
    MouseY,
    MouseWidth,
    SplitX,
}

impl KitSliderKind {
    pub(crate) const ALL: [Self; 12] = [
        Self::GlowStrength,
        Self::KeyGap,
        Self::CornerRoundness,
        Self::Opacity,
        Self::Size,
        Self::KeyboardX,
        Self::KeyboardY,
        Self::KeyboardWidth,
        Self::MouseX,
        Self::MouseY,
        Self::MouseWidth,
        Self::SplitX,
    ];

    /// The bounds come from the kit format (ADR-0101); the protocol validates
    /// the same ranges in `bongocat-kit`, so a value the slider can produce is
    /// always in range.
    pub(crate) const fn bounds(self) -> (f32, f32) {
        match self {
            Self::GlowStrength => (0.0, 100.0),
            Self::KeyGap | Self::CornerRoundness => (0.0, 50.0),
            Self::Opacity => (1.0, 100.0),
            Self::Size => (25.0, 400.0),
            Self::SplitX => (10.0, 90.0),
            Self::KeyboardWidth | Self::MouseWidth => (5.0, 100.0),
            Self::KeyboardX | Self::KeyboardY | Self::MouseX | Self::MouseY => (0.0, 100.0),
        }
    }

    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::GlowStrength => "glow-strength",
            Self::KeyGap => "key-gap",
            Self::CornerRoundness => "corner-roundness",
            Self::Opacity => "opacity",
            Self::Size => "size",
            Self::KeyboardX => "keyboard-x",
            Self::KeyboardY => "keyboard-y",
            Self::KeyboardWidth => "keyboard-width",
            Self::MouseX => "mouse-x",
            Self::MouseY => "mouse-y",
            Self::MouseWidth => "mouse-width",
            Self::SplitX => "split-x",
        }
    }

    pub(crate) const fn label_key(self) -> &'static str {
        match self {
            Self::GlowStrength => "kit.editor.glow_strength",
            Self::KeyGap => "kit.editor.key_gap",
            Self::CornerRoundness => "kit.editor.corner_roundness",
            Self::Opacity => "kit.editor.opacity",
            Self::Size => "kit.editor.size",
            Self::KeyboardX => "kit.editor.keyboard_x",
            Self::KeyboardY => "kit.editor.keyboard_y",
            Self::KeyboardWidth => "kit.editor.keyboard_width",
            Self::MouseX => "kit.editor.mouse_x",
            Self::MouseY => "kit.editor.mouse_y",
            Self::MouseWidth => "kit.editor.mouse_width",
            Self::SplitX => "kit.editor.split_line",
        }
    }

    pub(crate) fn value(self, editor: &SettingsKitEditor) -> u16 {
        match self {
            Self::GlowStrength => u16::from(editor.style.glow_strength),
            Self::KeyGap => u16::from(editor.style.key_gap_percent),
            Self::CornerRoundness => u16::from(editor.style.corner_roundness_percent),
            Self::Opacity => u16::from(editor.style.opacity_percent),
            Self::Size => editor.style.size_percent,
            Self::KeyboardX => u16::from(editor.keyboard.placement.x_percent),
            Self::KeyboardY => u16::from(editor.keyboard.placement.y_percent),
            Self::KeyboardWidth => u16::from(editor.keyboard.placement.width_percent),
            Self::MouseX => u16::from(editor.mouse.placement.x_percent),
            Self::MouseY => u16::from(editor.mouse.placement.y_percent),
            Self::MouseWidth => u16::from(editor.mouse.placement.width_percent),
            Self::SplitX => u16::from(editor.split_x_percent),
        }
    }

    /// Write this control's value into `edit`, using `editor` for the other
    /// placement fields of the same layer. Returns false for a value outside
    /// the slider bounds (which the slider cannot produce).
    pub(crate) fn set(
        self,
        edit: &mut SettingsKitEdit,
        editor: &SettingsKitEditor,
        value: f32,
    ) -> bool {
        if !value.is_finite() {
            return false;
        }
        let (min, max) = self.bounds();
        let rounded = value.round();
        if rounded < min || rounded > max {
            return false;
        }
        let value = rounded as u16;
        let small = u8::try_from(value).unwrap_or(u8::MAX);
        let mut keyboard = |change: fn(&mut SettingsKitPlacement, u8)| {
            let mut placement = editor.keyboard.placement;
            change(&mut placement, small);
            edit.keyboard.placement = Some(placement);
        };
        let mut mouse = |change: fn(&mut SettingsKitPlacement, u8)| {
            let mut placement = editor.mouse.placement;
            change(&mut placement, small);
            edit.mouse.placement = Some(placement);
        };
        match self {
            Self::GlowStrength => edit.style.glow_strength = Some(small),
            Self::KeyGap => edit.style.key_gap_percent = Some(small),
            Self::CornerRoundness => edit.style.corner_roundness_percent = Some(small),
            Self::Opacity => edit.style.opacity_percent = Some(small),
            Self::Size => edit.style.size_percent = Some(value),
            Self::KeyboardX => keyboard(|placement, value| placement.x_percent = value),
            Self::KeyboardY => keyboard(|placement, value| placement.y_percent = value),
            Self::KeyboardWidth => keyboard(|placement, value| placement.width_percent = value),
            Self::MouseX => mouse(|placement, value| placement.x_percent = value),
            Self::MouseY => mouse(|placement, value| placement.y_percent = value),
            Self::MouseWidth => mouse(|placement, value| placement.width_percent = value),
            Self::SplitX => edit.split_x_percent = Some(small),
        }
        true
    }
}

/// One color control of the kit editor.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum KitColorKind {
    Key,
    Glow,
    Label,
    Mouse,
    Background,
}

impl KitColorKind {
    pub(crate) const ALL: [Self; 5] = [
        Self::Key,
        Self::Glow,
        Self::Label,
        Self::Mouse,
        Self::Background,
    ];

    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::Key => "key",
            Self::Glow => "glow",
            Self::Label => "label",
            Self::Mouse => "mouse",
            Self::Background => "background",
        }
    }

    pub(crate) const fn label_key(self) -> &'static str {
        match self {
            Self::Key => "kit.editor.color.key",
            Self::Glow => "kit.editor.color.glow",
            Self::Label => "kit.editor.color.label",
            Self::Mouse => "kit.editor.color.mouse",
            Self::Background => "kit.editor.color.background",
        }
    }

    pub(crate) const fn value(self, editor: &SettingsKitEditor) -> [u8; 4] {
        match self {
            Self::Key => editor.style.key_color,
            Self::Glow => editor.style.glow_color,
            Self::Label => editor.style.label_color,
            Self::Mouse => editor.style.mouse_color,
            Self::Background => editor.style.background_color,
        }
    }

    pub(crate) fn set(self, edit: &mut SettingsKitEdit, color: [u8; 4]) {
        match self {
            Self::Key => edit.style.key_color = Some(color),
            Self::Glow => edit.style.glow_color = Some(color),
            Self::Label => edit.style.label_color = Some(color),
            Self::Mouse => edit.style.mouse_color = Some(color),
            Self::Background => edit.style.background_color = Some(color),
        }
    }
}

pub(crate) fn kit_color_hsla(color: [u8; 4]) -> Hsla {
    Hsla::from(gpui_kit::Rgba {
        r: f32::from(color[0]) / 255.0,
        g: f32::from(color[1]) / 255.0,
        b: f32::from(color[2]) / 255.0,
        a: f32::from(color[3]) / 255.0,
    })
}

pub(crate) fn kit_color_from_hsla(color: Hsla) -> [u8; 4] {
    let rgba = color.to_rgb();
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    [
        channel(rgba.r),
        channel(rgba.g),
        channel(rgba.b),
        channel(rgba.a),
    ]
}

/// The identifier suffix one theme's button and test id use.
const fn theme_id(theme: SettingsKitTheme) -> &'static str {
    match theme {
        SettingsKitTheme::Classic => "classic",
        SettingsKitTheme::Dark => "dark",
        SettingsKitTheme::Light => "light",
        SettingsKitTheme::Neon => "neon",
        SettingsKitTheme::Retro => "retro",
        SettingsKitTheme::Minimal => "minimal",
    }
}

/// The identifier suffix one key shape's button uses.
const fn shape_id(shape: SettingsKitKeyShape) -> &'static str {
    match shape {
        SettingsKitKeyShape::Square => "square",
        SettingsKitKeyShape::Rounded => "rounded",
        SettingsKitKeyShape::Pill => "pill",
    }
}

/// The identifier suffix one keyboard size's button uses.
const fn size_id(size: SettingsKitKeyboardSize) -> &'static str {
    match size {
        SettingsKitKeyboardSize::Sixty => "60",
        SettingsKitKeyboardSize::SixtyFive => "65",
        SettingsKitKeyboardSize::SeventyFive => "75",
        SettingsKitKeyboardSize::Tenkeyless => "tkl",
        SettingsKitKeyboardSize::Full => "full",
    }
}

/// The theme's name key in the catalog.
const fn theme_label_key(theme: SettingsKitTheme) -> &'static str {
    match theme {
        SettingsKitTheme::Classic => "kit.theme.classic",
        SettingsKitTheme::Dark => "kit.theme.dark",
        SettingsKitTheme::Light => "kit.theme.light",
        SettingsKitTheme::Neon => "kit.theme.neon",
        SettingsKitTheme::Retro => "kit.theme.retro",
        SettingsKitTheme::Minimal => "kit.theme.minimal",
    }
}

/// The key shape's name key in the catalog.
const fn shape_label_key(shape: SettingsKitKeyShape) -> &'static str {
    match shape {
        SettingsKitKeyShape::Square => "kit.shape.square",
        SettingsKitKeyShape::Rounded => "kit.shape.rounded",
        SettingsKitKeyShape::Pill => "kit.shape.pill",
    }
}

/// The keyboard size's name key in the catalog.
const fn size_label_key(size: SettingsKitKeyboardSize) -> &'static str {
    match size {
        SettingsKitKeyboardSize::Sixty => "kit.size.sixty",
        SettingsKitKeyboardSize::SixtyFive => "kit.size.sixty_five",
        SettingsKitKeyboardSize::SeventyFive => "kit.size.seventy_five",
        SettingsKitKeyboardSize::Tenkeyless => "kit.size.tkl",
        SettingsKitKeyboardSize::Full => "kit.size.full",
    }
}

/// The name the save dialog opens with for a kit.
pub(crate) fn kit_export_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|ch| match ch {
            '/' | '\\' | ':' | '*' | '?' | '\u{22}' | '<' | '>' | '|' => '_',
            ch if ch.is_control() => '_',
            ch => ch,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    let base = if trimmed.is_empty() { "kit" } else { trimmed };
    format!("{base}.bckit")
}

/// The editor state the controls display: the optimistic draft while changes
/// are on their way to the worker, otherwise the snapshot's accepted values.
pub(super) fn editor_state(view: &SettingsView) -> Option<SettingsKitEditor> {
    view.kit_edit_draft.clone().or_else(|| {
        view.snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.kit.as_ref())
            .map(|kit| kit.editor.clone())
    })
}

/// Apply the fields present in `edit` to a copy of `editor`.
pub(crate) fn apply_kit_edit_locally(
    editor: &SettingsKitEditor,
    edit: &SettingsKitEdit,
) -> SettingsKitEditor {
    let mut next = editor.clone();
    if let Some(theme) = edit.style.theme {
        next.style.theme = theme;
    }
    if let Some(value) = edit.style.key_color {
        next.style.key_color = value;
    }
    if let Some(value) = edit.style.glow_color {
        next.style.glow_color = value;
    }
    if let Some(value) = edit.style.label_color {
        next.style.label_color = value;
    }
    if let Some(value) = edit.style.mouse_color {
        next.style.mouse_color = value;
    }
    if let Some(value) = edit.style.background_color {
        next.style.background_color = value;
    }
    if let Some(value) = edit.style.key_shape {
        next.style.key_shape = value;
    }
    if let Some(value) = edit.style.glow_strength {
        next.style.glow_strength = value;
    }
    if let Some(value) = edit.style.key_gap_percent {
        next.style.key_gap_percent = value;
    }
    if let Some(value) = edit.style.corner_roundness_percent {
        next.style.corner_roundness_percent = value;
    }
    if let Some(value) = edit.style.opacity_percent {
        next.style.opacity_percent = value;
    }
    if let Some(value) = edit.style.size_percent {
        next.style.size_percent = value;
    }
    if let Some(value) = edit.keyboard.visible {
        next.keyboard.visible = value;
    }
    if let Some(value) = edit.keyboard.size {
        next.keyboard.size = value;
    }
    if let Some(value) = edit.keyboard.show_function_row {
        next.keyboard.show_function_row = value;
    }
    if let Some(value) = edit.keyboard.show_number_row {
        next.keyboard.show_number_row = value;
    }
    if let Some(value) = edit.keyboard.gaming_cluster {
        next.keyboard.gaming_cluster = value;
    }
    if let Some(value) = edit.keyboard.placement {
        next.keyboard.placement = value;
    }
    if let Some(value) = edit.mouse.visible {
        next.mouse.visible = value;
    }
    if let Some(value) = edit.mouse.placement {
        next.mouse.placement = value;
    }
    if let Some(value) = edit.show_key_labels {
        next.show_key_labels = value;
    }
    if let Some(value) = edit.split_x_percent {
        next.split_x_percent = value;
    }
    if let Some(value) = edit.pin_wasd_left {
        next.pin_wasd_left = value;
    }
    next
}

fn take_newer<T>(older: &mut Option<T>, newer: Option<T>) {
    if newer.is_some() {
        *older = newer;
    }
}

/// Merge a newer pending patch into an older one; a field the newer patch sets
/// wins, and a field it leaves out keeps the older patch's value.
pub(crate) fn merge_kit_edits(
    mut older: SettingsKitEdit,
    newer: SettingsKitEdit,
) -> SettingsKitEdit {
    take_newer(&mut older.style.theme, newer.style.theme);
    take_newer(&mut older.style.key_color, newer.style.key_color);
    take_newer(&mut older.style.glow_color, newer.style.glow_color);
    take_newer(&mut older.style.label_color, newer.style.label_color);
    take_newer(&mut older.style.mouse_color, newer.style.mouse_color);
    take_newer(
        &mut older.style.background_color,
        newer.style.background_color,
    );
    take_newer(&mut older.style.key_shape, newer.style.key_shape);
    take_newer(&mut older.style.glow_strength, newer.style.glow_strength);
    take_newer(
        &mut older.style.key_gap_percent,
        newer.style.key_gap_percent,
    );
    take_newer(
        &mut older.style.corner_roundness_percent,
        newer.style.corner_roundness_percent,
    );
    take_newer(
        &mut older.style.opacity_percent,
        newer.style.opacity_percent,
    );
    take_newer(&mut older.style.size_percent, newer.style.size_percent);
    take_newer(&mut older.keyboard.visible, newer.keyboard.visible);
    take_newer(&mut older.keyboard.size, newer.keyboard.size);
    take_newer(
        &mut older.keyboard.show_function_row,
        newer.keyboard.show_function_row,
    );
    take_newer(
        &mut older.keyboard.show_number_row,
        newer.keyboard.show_number_row,
    );
    take_newer(
        &mut older.keyboard.gaming_cluster,
        newer.keyboard.gaming_cluster,
    );
    take_newer(&mut older.keyboard.placement, newer.keyboard.placement);
    take_newer(&mut older.mouse.visible, newer.mouse.visible);
    take_newer(&mut older.mouse.placement, newer.mouse.placement);
    take_newer(&mut older.show_key_labels, newer.show_key_labels);
    take_newer(&mut older.split_x_percent, newer.split_x_percent);
    take_newer(&mut older.pin_wasd_left, newer.pin_wasd_left);
    older
}

fn edit_with(change: impl FnOnce(&mut SettingsKitEdit)) -> SettingsKitEdit {
    let mut edit = SettingsKitEdit::default();
    change(&mut edit);
    edit
}

impl SettingsView {
    /// Show the editor controls the accepted or optimistic kit state.
    pub(super) fn kit_edit_state(&self) -> Option<SettingsKitEditor> {
        editor_state(self)
    }

    /// Sync the slider and color picker entities to the editor state on screen.
    pub(super) fn sync_kit_editor_controls(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.kit_edit_state() else {
            return;
        };
        for (kind, state) in &self.kit_sliders {
            let value = f32::from(kind.value(&editor));
            if state.read(cx).value() != SliderValue::Single(value) {
                state.update(cx, |state, cx| state.set_value(value, window, cx));
            }
        }
        for (kind, state) in &self.kit_colors {
            let bytes = kind.value(&editor);
            let differs = state.read(cx).value().map(kit_color_from_hsla) != Some(bytes);
            if differs {
                state.update(cx, |state, cx| {
                    state.set_value(kit_color_hsla(bytes), window, cx);
                });
            }
        }
    }

    pub(super) fn on_kit_slider_event(
        &mut self,
        kind: KitSliderKind,
        event: &SliderEvent,
        cx: &mut Context<Self>,
    ) {
        let value = match event {
            SliderEvent::Change(value) | SliderEvent::Release(value) => *value,
        };
        let SliderValue::Single(value) = value else {
            return;
        };
        let Some(editor) = self.kit_edit_state() else {
            return;
        };
        let mut edit = SettingsKitEdit::default();
        if !kind.set(&mut edit, &editor, value) {
            return;
        }
        let immediate = matches!(event, SliderEvent::Release(..));
        self.edit_kit(edit, immediate, cx);
    }

    pub(super) fn on_kit_color_change(
        &mut self,
        kind: KitColorKind,
        color: Hsla,
        cx: &mut Context<Self>,
    ) {
        let bytes = kit_color_from_hsla(color);
        let Some(current) = self.kit_edit_state() else {
            return;
        };
        if kind.value(&current) == bytes {
            return;
        }
        let mut edit = SettingsKitEdit::default();
        kind.set(&mut edit, bytes);
        self.edit_kit(edit, false, cx);
    }

    /// Apply one user change to the editor: update the optimistic draft, queue
    /// the patch for the in-flight command, and send now or after a short
    /// quiet period.
    pub(super) fn edit_kit(
        &mut self,
        edit: SettingsKitEdit,
        immediate: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.kit_controls_ready() {
            return;
        }
        let Some(current) = self.kit_edit_state() else {
            return;
        };
        let next = apply_kit_edit_locally(&current, &edit);
        if next == current {
            if immediate {
                self.flush_kit_edit(cx);
            }
            return;
        }
        self.kit_edit_draft = Some(next);
        self.kit_edit_pending = Some(match self.kit_edit_pending.take() {
            Some(pending) => merge_kit_edits(pending, edit),
            None => edit,
        });
        if immediate {
            self.flush_kit_edit(cx);
        } else {
            self.schedule_kit_edit_flush(cx);
        }
        cx.notify();
    }

    fn schedule_kit_edit_flush(&mut self, cx: &mut Context<Self>) {
        self.kit_edit_timer_generation = self.kit_edit_timer_generation.saturating_add(1);
        let generation = self.kit_edit_timer_generation;
        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            executor.timer(crate::SETTINGS_PATCH_DEBOUNCE).await;
            let _ = this.update(cx, |view, cx| {
                if generation == view.kit_edit_timer_generation {
                    view.flush_kit_edit(cx);
                }
            });
        })
        .detach();
    }

    /// Send the pending patch when no edit command is already in flight.
    pub(super) fn flush_kit_edit(&mut self, cx: &mut Context<Self>) {
        if self.kit_edit_inflight || !self.kit_controls_ready() {
            return;
        }
        let Some(edit) = self.kit_edit_pending.take() else {
            if self.kit_edit_draft.is_some() {
                self.kit_edit_draft = None;
                cx.notify();
            }
            return;
        };
        self.kit_edit_timer_generation = self.kit_edit_timer_generation.saturating_add(1);
        self.kit_edit_inflight = true;
        cx.notify();
        let client = self.client.clone();
        cx.spawn(async move |this, cx| {
            let result = client.update_kit(edit).await;
            let _ = this.update(cx, |view, cx| {
                view.kit_edit_inflight = false;
                match result {
                    Ok(snapshot) => {
                        view.apply_kit_snapshot(snapshot, false);
                    }
                    Err(error) => {
                        // A refused edit must not leave the optimistic draft
                        // on screen: the controls return to the accepted kit.
                        view.pending_notification = Some(error);
                        view.kit_edit_pending = None;
                        view.kit_edit_draft = None;
                        view.kit_edit_timer_generation =
                            view.kit_edit_timer_generation.saturating_add(1);
                    }
                }
                if view.kit_edit_pending.is_some() {
                    view.flush_kit_edit(cx);
                } else if !view.kit_edit_inflight {
                    view.kit_edit_draft = None;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn reset_kit_editor_state(&mut self) {
        self.kit_edit_draft = None;
        self.kit_edit_pending = None;
        self.kit_edit_timer_generation = self.kit_edit_timer_generation.saturating_add(1);
    }

    /// Open the save dialog and export the active kit to the chosen file.
    ///
    /// An editor change that is still waiting for its debounce or its reply
    /// blocks the export: the `.bckit` file must contain every change the
    /// controls already show, so the user waits for the edit instead of
    /// exporting an older kit.
    pub(super) fn export_kit(&mut self, cx: &mut Context<Self>) {
        if self.kit_export_pending
            || self.kit_import_pending
            || self.kit_clear_pending
            || self.kit_picture_pending
            || self.kit_edit_pending.is_some()
            || self.kit_edit_inflight
            || self.snapshot.is_none()
        {
            return;
        }
        let Some(name) = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.kit.as_ref())
            .map(|kit| kit.info.name.clone())
        else {
            return;
        };
        let (sender, receiver) = async_channel::bounded(1);
        let picking = Box::new(move |result| {
            let _ = sender.try_send(result);
        });
        if let Err(error) = pick_kit_export_path(kit_export_file_name(&name), picking) {
            self.pending_notification = Some(kit_source_picker_error(error));
            cx.notify();
            return;
        }
        self.kit_export_pending = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = receiver
                .recv()
                .await
                .unwrap_or(Err(KitSourcePickerError::BackendUnavailable));
            let _ = this.update(cx, |view, cx| match result {
                Ok(KitSourcePickerOutcome::Selected(destination)) => {
                    view.run_kit_export(destination, cx);
                }
                Ok(KitSourcePickerOutcome::Cancelled) => {
                    view.kit_export_pending = false;
                    view.flush_kit_edit(cx);
                    cx.notify();
                }
                Err(error) => {
                    view.kit_export_pending = false;
                    view.pending_notification = Some(kit_source_picker_error(error));
                    view.flush_kit_edit(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn run_kit_export(&mut self, destination: PathBuf, cx: &mut Context<Self>) {
        self.kit_export_pending = true;
        cx.notify();
        let client = self.client.clone();
        cx.spawn(async move |this, cx| {
            let result = client.export_kit(destination).await;
            let _ = this.update(cx, |view, cx| {
                view.kit_export_pending = false;
                match result {
                    Ok(snapshot) => {
                        view.apply_kit_snapshot(snapshot, false);
                        view.kit_export_success_pending = true;
                    }
                    Err(error) => view.pending_notification = Some(error),
                }
                // No edit may start while an export is out, but a change that
                // was queued before it is sent as soon as the export settles.
                view.flush_kit_edit(cx);
                cx.notify();
            });
        })
        .detach();
    }
}

fn editor_label(locale: &'static str, key: &'static str) -> String {
    bongocat_i18n::text(locale, key).to_owned()
}

fn option_row(
    row_id: &'static str,
    label: String,
    buttons: Vec<AnyElement>,
    tokens: Tokens,
) -> AnyElement {
    div()
        .id(SharedString::from(format!("kit-option-row-{row_id}")))
        .test_support()
        .flex()
        .items_start()
        .gap_3()
        .child(
            div()
                .w(px(112.0))
                .flex_none()
                .pt(px(4.0))
                .text_sm()
                .text_color(tokens.muted)
                .child(label),
        )
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .children(buttons),
        )
        .into_any_element()
}

fn option_button(
    handle: &Entity<SettingsView>,
    id: SharedString,
    label: String,
    selected: bool,
    busy: bool,
    edit: SettingsKitEdit,
) -> AnyElement {
    let handle = handle.clone();
    Button::new(id)
        .label(label)
        .toggled(selected)
        .disabled(busy)
        .on_click(move |_, _, cx| {
            handle.update(cx, |view, cx| view.edit_kit(edit.clone(), true, cx));
        })
        .into_any_element()
}

fn theme_buttons(
    handle: &Entity<SettingsView>,
    current: SettingsKitTheme,
    busy: bool,
    locale: &'static str,
) -> Vec<AnyElement> {
    SettingsKitTheme::ALL
        .into_iter()
        .map(|theme| {
            option_button(
                handle,
                SharedString::from(format!("kit-theme-{}", theme_id(theme))),
                editor_label(locale, theme_label_key(theme)),
                current == theme,
                busy,
                edit_with(|edit| edit.style.theme = Some(theme)),
            )
        })
        .collect()
}

fn shape_buttons(
    handle: &Entity<SettingsView>,
    current: SettingsKitKeyShape,
    busy: bool,
    locale: &'static str,
) -> Vec<AnyElement> {
    SettingsKitKeyShape::ALL
        .into_iter()
        .map(|shape| {
            option_button(
                handle,
                SharedString::from(format!("kit-shape-{}", shape_id(shape))),
                editor_label(locale, shape_label_key(shape)),
                current == shape,
                busy,
                edit_with(|edit| edit.style.key_shape = Some(shape)),
            )
        })
        .collect()
}

fn size_buttons(
    handle: &Entity<SettingsView>,
    current: SettingsKitKeyboardSize,
    busy: bool,
    locale: &'static str,
) -> Vec<AnyElement> {
    SettingsKitKeyboardSize::ALL
        .into_iter()
        .map(|size| {
            option_button(
                handle,
                SharedString::from(format!("kit-keyboard-size-{}", size_id(size))),
                editor_label(locale, size_label_key(size)),
                current == size,
                busy,
                edit_with(|edit| edit.keyboard.size = Some(size)),
            )
        })
        .collect()
}

fn switch_item(
    handle: &Entity<SettingsView>,
    id: &'static str,
    label: String,
    checked: bool,
    busy: bool,
    tokens: Tokens,
    edit_for: fn(bool) -> SettingsKitEdit,
) -> AnyElement {
    let handle = handle.clone();
    div()
        .id(SharedString::from(format!("kit-switch-item-{id}")))
        .test_support()
        .flex()
        .items_center()
        .gap_2()
        .child(div().text_sm().text_color(tokens.muted).child(label))
        .child(
            Switch::new(SharedString::from(format!("kit-switch-{id}")))
                .checked(checked)
                .disabled(busy)
                .on_click(move |value: &bool, _window, cx| {
                    let edit = edit_for(*value);
                    handle.update(cx, |view, cx| view.edit_kit(edit, true, cx));
                }),
        )
        .into_any_element()
}

/// The identifier suffix one custom-picture layer uses.
const fn picture_layer_id(layer: SettingsKitPictureLayer) -> &'static str {
    match layer {
        SettingsKitPictureLayer::Keyboard => "keyboard",
        SettingsKitPictureLayer::Mouse => "mouse",
    }
}

/// The name key of one custom-picture layer in the catalog.
const fn picture_layer_label_key(layer: SettingsKitPictureLayer) -> &'static str {
    match layer {
        SettingsKitPictureLayer::Keyboard => "kit.editor.custom_picture.keyboard",
        SettingsKitPictureLayer::Mouse => "kit.editor.custom_picture.mouse",
    }
}

fn custom_picture_row(
    handle: &Entity<SettingsView>,
    layer: SettingsKitPictureLayer,
    has_picture: bool,
    busy: bool,
    locale: &'static str,
    tokens: Tokens,
) -> AnyElement {
    let suffix = picture_layer_id(layer);
    let choose_view = handle.clone();
    let choose = Button::new(SharedString::from(format!("kit-choose-{suffix}-picture")))
        .label(editor_label(locale, "kit.editor.custom_picture.choose"))
        .with_variant(ButtonVariant::Default)
        .disabled(busy)
        .on_click(move |_, _, cx| {
            choose_view.update(cx, |view, cx| view.choose_kit_picture(layer, cx));
        });
    let remove_view = handle.clone();
    let remove = Button::new(SharedString::from(format!("kit-remove-{suffix}-picture")))
        .label(editor_label(locale, "kit.editor.custom_picture.remove"))
        .with_variant(ButtonVariant::Default)
        .disabled(busy)
        .on_click(move |_, _, cx| {
            remove_view.update(cx, |view, cx| view.remove_kit_picture(layer, cx));
        });
    div()
        .id(SharedString::from(format!("kit-custom-picture-{suffix}")))
        .test_support()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(
            div()
                .text_sm()
                .text_color(tokens.muted)
                .child(editor_label(locale, picture_layer_label_key(layer))),
        )
        .child(choose)
        .when(has_picture, |el| el.child(remove))
        .into_any_element()
}

/// The optional custom keyboard and mouse pictures of the layout section.
fn custom_pictures_group(
    handle: &Entity<SettingsView>,
    editor: &SettingsKitEditor,
    busy: bool,
    locale: &'static str,
    tokens: Tokens,
) -> AnyElement {
    div()
        .id("kit-editor-pictures")
        .test_support()
        .flex()
        .flex_col()
        .gap_2()
        .pt_2()
        .child(
            div()
                .font_semibold()
                .child(editor_label(locale, "kit.editor.custom_picture.title")),
        )
        .child(
            div()
                .text_sm()
                .text_color(tokens.muted)
                .child(editor_label(locale, "kit.editor.custom_picture.hint")),
        )
        .child(custom_picture_row(
            handle,
            SettingsKitPictureLayer::Keyboard,
            editor.keyboard_custom_picture,
            busy,
            locale,
            tokens,
        ))
        .child(custom_picture_row(
            handle,
            SettingsKitPictureLayer::Mouse,
            editor.mouse_custom_picture,
            busy,
            locale,
            tokens,
        ))
        .into_any_element()
}

fn slider_row(
    kind: KitSliderKind,
    sliders: &BTreeMap<KitSliderKind, Entity<SliderState>>,
    editor: &SettingsKitEditor,
    busy: bool,
    locale: &'static str,
    tokens: Tokens,
) -> AnyElement {
    let value = kind.value(editor);
    let label = editor_label(locale, kind.label_key());
    let slider = sliders.get(&kind).map_or_else(
        || div().into_any_element(),
        |state| {
            Slider::new(state)
                .disabled(busy)
                .w_full()
                .into_any_element()
        },
    );
    div()
        .id(SharedString::from(format!("kit-slider-{}", kind.id())))
        .test_support()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(div().text_sm().text_color(tokens.muted).child(label))
                .child(
                    div()
                        .text_sm()
                        .text_color(tokens.text)
                        .child(format!("{value}%")),
                ),
        )
        .child(slider)
        .into_any_element()
}

fn color_row(
    kind: KitColorKind,
    colors: &BTreeMap<KitColorKind, Entity<ColorPickerState>>,
    busy: bool,
    locale: &'static str,
    tokens: Tokens,
) -> AnyElement {
    let label = editor_label(locale, kind.label_key());
    let picker = colors.get(&kind).map_or_else(
        || div().into_any_element(),
        |state| {
            div()
                .when(busy, |el| el.opacity(0.5))
                .child(ColorPicker::new(state))
                .into_any_element()
        },
    );
    div()
        .id(SharedString::from(format!("kit-color-{}", kind.id())))
        .test_support()
        .flex()
        .items_center()
        .gap_2()
        .child(div().text_sm().text_color(tokens.muted).child(label))
        .child(picker)
        .into_any_element()
}

/// The style, layout and paw-split sections of the Picture kits page.
pub(super) fn editor_sections(
    handle: &Entity<SettingsView>,
    sliders: &BTreeMap<KitSliderKind, Entity<SliderState>>,
    colors: &BTreeMap<KitColorKind, Entity<ColorPickerState>>,
    editor: &SettingsKitEditor,
    busy: bool,
    locale: &'static str,
    tokens: Tokens,
) -> Vec<AnyElement> {
    let mut style = kit_page::section(tokens)
        .id("kit-editor-style")
        .test_support()
        .child(
            div()
                .font_semibold()
                .child(editor_label(locale, "kit.editor.style.title")),
        )
        .child(option_row(
            "theme",
            editor_label(locale, "kit.editor.style.theme"),
            theme_buttons(handle, editor.style.theme, busy, locale),
            tokens,
        ))
        .child(option_row(
            "key-shape",
            editor_label(locale, "kit.editor.style.key_shape"),
            shape_buttons(handle, editor.style.key_shape, busy, locale),
            tokens,
        ))
        .child(
            div().flex().flex_wrap().items_center().gap_2().children(
                KitColorKind::ALL
                    .into_iter()
                    .map(|kind| color_row(kind, colors, busy, locale, tokens)),
            ),
        );
    for kind in [
        KitSliderKind::GlowStrength,
        KitSliderKind::KeyGap,
        KitSliderKind::CornerRoundness,
        KitSliderKind::Opacity,
        KitSliderKind::Size,
    ] {
        style = style.child(slider_row(kind, sliders, editor, busy, locale, tokens));
    }

    let mut layout = kit_page::section(tokens)
        .id("kit-editor-layout")
        .test_support()
        .child(
            div()
                .font_semibold()
                .child(editor_label(locale, "kit.editor.layout.title")),
        )
        .child(option_row(
            "keyboard-size",
            editor_label(locale, "kit.editor.keyboard_size"),
            size_buttons(handle, editor.keyboard.size, busy, locale),
            tokens,
        ))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .child(switch_item(
                    handle,
                    "keyboard-visible",
                    editor_label(locale, "kit.editor.keyboard_visible"),
                    editor.keyboard.visible,
                    busy,
                    tokens,
                    |value| edit_with(|edit| edit.keyboard.visible = Some(value)),
                ))
                .child(switch_item(
                    handle,
                    "mouse-visible",
                    editor_label(locale, "kit.editor.mouse_visible"),
                    editor.mouse.visible,
                    busy,
                    tokens,
                    |value| edit_with(|edit| edit.mouse.visible = Some(value)),
                ))
                .child(switch_item(
                    handle,
                    "show-function-row",
                    editor_label(locale, "kit.editor.show_function_row"),
                    editor.keyboard.show_function_row,
                    busy,
                    tokens,
                    |value| edit_with(|edit| edit.keyboard.show_function_row = Some(value)),
                ))
                .child(switch_item(
                    handle,
                    "show-number-row",
                    editor_label(locale, "kit.editor.show_number_row"),
                    editor.keyboard.show_number_row,
                    busy,
                    tokens,
                    |value| edit_with(|edit| edit.keyboard.show_number_row = Some(value)),
                ))
                .child(switch_item(
                    handle,
                    "gaming-cluster",
                    editor_label(locale, "kit.editor.gaming_cluster"),
                    editor.keyboard.gaming_cluster,
                    busy,
                    tokens,
                    |value| edit_with(|edit| edit.keyboard.gaming_cluster = Some(value)),
                ))
                .child(switch_item(
                    handle,
                    "show-key-labels",
                    editor_label(locale, "kit.editor.show_key_labels"),
                    editor.show_key_labels,
                    busy,
                    tokens,
                    |value| edit_with(|edit| edit.show_key_labels = Some(value)),
                )),
        );
    for kind in [
        KitSliderKind::KeyboardX,
        KitSliderKind::KeyboardY,
        KitSliderKind::KeyboardWidth,
        KitSliderKind::MouseX,
        KitSliderKind::MouseY,
        KitSliderKind::MouseWidth,
    ] {
        layout = layout.child(slider_row(kind, sliders, editor, busy, locale, tokens));
    }
    layout = layout.child(custom_pictures_group(handle, editor, busy, locale, tokens));

    let mapping = kit_page::section(tokens)
        .id("kit-editor-mapping")
        .test_support()
        .child(
            div()
                .font_semibold()
                .child(editor_label(locale, "kit.editor.mapping.title")),
        )
        .child(slider_row(
            KitSliderKind::SplitX,
            sliders,
            editor,
            busy,
            locale,
            tokens,
        ))
        .child(switch_item(
            handle,
            "pin-wasd-left",
            editor_label(locale, "kit.editor.pin_wasd_left"),
            editor.pin_wasd_left,
            busy,
            tokens,
            |value| edit_with(|edit| edit.pin_wasd_left = Some(value)),
        ));

    vec![
        style.into_any_element(),
        layout.into_any_element(),
        mapping.into_any_element(),
    ]
}
