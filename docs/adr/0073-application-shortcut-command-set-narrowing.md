# ADR-0073: Narrow the Application Shortcut Set to Five Commands

Status: Accepted (2026-09-27)

## Background

The application commands in `shortcuts.command_bindings` are a closed set, implemented both ways by `ShortcutCommand::parse` / `as_str`. It previously had eight values, of which `toggle_mirror`, `toggle_click_through` and `toggle_always_on_top` only connected three switches that were already visible elsewhere to the keyboard:

- Model horizontal mirror: `model.mirror` (the settings page's "Model behavior") and the model window's right-click menu.
- Mouse click-through: `overlay.click_through` (the settings page's "Model window") and the tray/right-click menu check item (ADR-0068).
- Always on top: `overlay.always_on_top`, also with controls in those two places.

In other words, these three values exposed the same state a third time. When users change these three items they usually already have the mouse in hand; the scenarios that truly depend on the keyboard alone (toggling the model without looking at the screen, opening settings, ignoring input by device type) are covered by the retained `toggle_overlay`, `open_settings` and three `toggle_ignore_*_input` commands.

## Decision

- The closed set narrows to five: `toggle_overlay`, `open_settings`, `toggle_ignore_mouse_input`, `toggle_ignore_keyboard_input`, `toggle_ignore_gamepad_input`. The three removed `as_str` spellings are no longer legal commands.
- The three corresponding settings items and right-click menu items stay unchanged. What narrows is the "bindable shortcuts", not the capability: the default values, persistence paths, runtime projection and overlay window behavior of `model.mirror`, `overlay.click_through` and `overlay.always_on_top` do not change, nor do ADR-0068's menu tree and `SystemMenuAction`.
- This change goes directly into the current v1, with no migration, old command probing or fallback. A v1 document that still holds these three bindings is treated as corrupt and goes through the existing "latest valid backup -> default configuration" path. The default `command_bindings` is an empty list, so fresh configurations never depended on them.
- The shortcuts page's window scope consequently renders only these five rows; `bongocat-ui`'s `WINDOW_SHORTCUT_COMMANDS`, localized label mapping and the three `shortcuts.command_names.*` keys are deleted together, rather than leaving rows that can never render.

## Verification

- `bongocat-config` covers that the remaining five commands still round-trip closed and the removed spellings no longer parse.
- `bongocat-ui` covers that the window scope has exactly five rows, tab indexes still do not overlap on the shortened row order, and only the model behavior row carries the play control; the `bongocat-i18n` bidirectional key gate confirms the three copy keys and their references disappear together.
- `cargo fmt`, all three `cargo clippy -D warnings` passes, `cargo test --workspace`, `cargo check --workspace --release` and `tools/validate-locales.py` all pass.
- Not run: visual confirmation of shortcut registration and triggering on real Windows 10 1903+ and macOS 12+ machines, and the actual layout of the settings window rows. These remain ADR-0044 completion gates, which this ADR's automated evidence does not replace.

## Consequences

The configuration contract loses three commands, the UI protocol loses three `SettingsApplicationShortcut` values, and `apply_application_shortcut` loses three branches. Development configurations that still hold these three bindings fall back wholly to the backup or default configuration, which is the accepted cost of a direct v1 change.
