# ADR-0044: Global shortcuts use the global-hotkey registration backend

Status: Accepted
Date: 2026-09-17; revised 2026-09-25 for application-level input gate shortcuts
Supersedes: none (first ADR for the shortcut subsystem)

## Context

BongoCat shortcuts (application commands and model behaviors) were previously matched inside the input pipeline: Windows Raw Input / macOS CGEventTap mapped key edges to HID usage and fed them to `ShortcutMatcher`, and `ShortcutDispatcher` resolved and dispatched targets in-process. That matching was passive: registered chords still passed through to the foreground application, and shortcuts depended on the input service lifecycle (if the input service exited because of permissions or recovery failure, shortcuts stopped working too).

The product needs to align with the global shortcut semantics of the historical Tauri version: chords are registered and consumed by the operating system, and must trigger reliably while the application is unfocused or in the background. After review, the `global-hotkey` crate maintained by tauri-apps was chosen (latest stable on crates.io 0.8.0, Apache-2.0 OR MIT, actively maintained): Windows uses `RegisterHotKey`, macOS uses Carbon `RegisterEventHotKey`, matching the registration model of the historical implementation.

## Decision

- Introduce `global-hotkey = "=0.8.0"` only as a macOS/Windows target dependency of `bongocat-platform`. Chord parsing (`ShortcutChord`) stays in `bongocat-config`, and platform token → `keyboard_types::Code` mapping and registration management live in `bongocat-platform/src/shortcut.rs`.
- Add `GlobalShortcutService`: a single owner thread holds the `GlobalHotKeyManager`, polls the shared `ShortcutTable` every 50ms and performs incremental register/unregister, consumes `GlobalHotKeyEvent::receiver()` and then hands the target to the slimmed-down `ShortcutDispatcher::execute` (runtime trigger + application sink). Every publish point of `ShortcutTable::replace` (`set_shortcuts`, recording suspend/resume, behavior shortcut switches, restore defaults) is covered without adding a new notification channel.
- Platform thread model:
  - Windows: `WM_HOTKEY` is delivered to the thread queue that created the manager's hidden window; the owner thread runs a `MsgWaitForMultipleObjectsEx` + `PeekMessageW` message pump.
  - macOS: hotkey events are delivered by the Carbon handler on the main event loop (pumped by the application runloop); creating/registering/unregistering `RegisterEventHotKey` on the owner background thread has been verified feasible through a local reverse-control experiment.
- Remove `ShortcutMatcher` and all shortcut feed points in the input pipeline (`apply`/`reset`/`reconcile`); `WindowsInputService` / `MacInputService` lose their `_and_shortcuts` startup entry points, and `OverlayInteractionSinks` loses `shortcut_dispatcher`. Application lifecycle: the service starts during product run and, in `begin_product_shutdown`, stops before `overlay.stop_input()` and unregisters every registration.
- A failed registration does not block other bindings: chords already taken by another application or without a platform scancode (macOS ScrollLock/Pause have no Carbon scancode) are recorded in the `registration_failures` diagnostic, and the rest register normally.
- The configuration schema, behavior actions and UI recording flow are unchanged. The application targets of `ShortcutCommand` add `toggle_ignore_mouse_input`, `toggle_ignore_keyboard_input` and `toggle_ignore_gamepad_input` to the existing set; all three targets toggle and persist the corresponding model input gates through the same settings-service typed handoff, without directly changing runtime or platform input state.

## Consequences

- Behavior change: registered chords are consumed by the operating system and are no longer passed to the foreground application at the same time (matching the historical Tauri version; this is the expected semantics).
- On macOS, shortcut registration itself does not require Accessibility permission (Carbon registration), but full-keyboard monitoring for cat paw animation still depends on CGEventTap, and the TCC authorization requirement is unchanged.
- Shortcuts no longer fail with the input service; input service recovery/reset paths are fully decoupled from shortcut state, and the Issue #47 pressed-state reconciliation serves animation input only.
- The service detects rebinding by polling every 50ms; recording suspend/resume takes effect with ≤ 100ms latency.
- The three input gate shortcuts share the same recording, conflict and `commands_enabled` gate as ordinary application shortcuts; they only toggle model input projection, and reliable capture and pressed-state recovery for keyboard/mouse/gamepad are unaffected.
