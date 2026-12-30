# ADR-0068: Shared Context Menu for the Tray and Model Window

Status: Accepted (2026-09-25)

Revision: 2026-09-25 — adjusted after product feedback so the tray and the model window
context menu share one menu tree; this replaces the earlier "split menu trees" design in
this document.

## Context

The tray menu and the model window context menu both represent BongoCat's model window
control surface. Earlier we tried to split them into different menu trees by entry point,
but that made the same set of model window actions appear at different levels and with
different states in the two entry points, increasing maintenance and verification cost.

This change only adjusts how the menu tree is shared; it does not change ownership of
application state. The platform still produces only strongly typed `SystemMenuAction`,
the overlay still sends only a right-click request, and runtime, settings service and
renderer remain unaware of the menu tree.

## Decision

### One popup root, one owner

`bongocat-platform::SystemMenu` is the only tray/menu owner. It holds the `TrayIcon`,
one `muda::Menu` root, one model window `Submenu`, one set of menu items, the
`MenuEvent` receiver and a strongly typed event queue. Both the tray icon and the model
window right-click show this same menu tree:

```text
Settings
────────
Model window
  ├─ □ Hide model window
  ├─ □ Click-through
  ├─ □ Always on top
  └─ □ Hide on mouse hover
────────
Check for updates (created only when update capability is available)
────────
Quit BongoCat
```

The menu no longer offers source code, restart, version, scaling or opacity rows.
Source code and version are already available on the About page in Settings; scaling is
provided by the settings page and right-button drag; opacity stays on the settings page.
Check for updates is still created based on build/channel facts and does not show a
permanently disabled empty row.

### Action and state boundaries

Both entry points share the same set of native item instances and the same stable action
ids, mapped to `SystemMenuAction` by one `action_for_menu_id`. Application action
dispatch and revisioned settings commands do not add a menu-specific weak-typed protocol.

Menu presentation is still driven by the settings snapshot:

- Visibility uses the existing preference `settings.overlay.hide_model_window.label`; both
  the switch and the menu check item use "hidden" as the checked value. The startup
  default is unchecked, so the model window is visible by default.
- Click-through, always on top and hide on mouse hover reuse the existing preferences
  `settings.overlay.click_through.label`, `settings.overlay.always_on_top.label` and
  `settings.overlay.hide_on_mouse_hover.label`.
- Visibility is runtime session state and is not written to `config.json`; the menu and
  the settings page share the same runtime snapshot projection.
- If a check item's command fails, the application re-reads the current snapshot and
  writes the presentation back, so the native menu does not keep the optimistic checked
  state produced by the user's click.

### Lifecycle invariants

- The `TrayIcon` field must be declared before the menu root, `Submenu` and menu items;
  explicit shutdown hides the tray first, then stops input/runtime/frame/renderer/overlay
  in the established order.
- Overlay right-click uses only the real Windows HWND or macOS content `NSView`. It does
  not borrow the tray's hidden window and does not create a second owner inside the
  overlay.
- The menu root, model window submenu and all update/text/check operations run on the
  platform UI main thread. During menu tracking, events may only be sent into the
  existing bounded queue; a callback must not destroy `SystemMenu` or the overlay.
- The version, features and replacement boundary of `muda` and `tray-icon` remain fixed
  by ADR-0031; third-party types do not enter the public business API.

## Verification

- Platform crate unit tests pin the current action id set and assert that visibility,
  click-through, always-on-top, hide-on-mouse-hover, settings, update and quit actions all
  exist; removed source code, restart and version ids produce no action.
- Menu layout contract tests assert that the tray and the model window right-click share
  the same root items and that the model window submenu contains four check items.
- Bidirectional locale key gates ensure that `navigation.model_window.title`, the existing
  preference copy for visibility/click-through/always-on-top/mouse hover, and the existing
  About `update.about.label` resolve; the menu adds no duplicate copy keys.
- macOS/Windows release system-menu smoke continues to cover tray visibility, settings
  restoration, visibility action, runtime snapshot changes and orderly shutdown; it does
  not replace real popup opening and click verification.
- Before release, real-machine confirmation is still required on both targets: the tray
  and model window right-click show the same hierarchy, submenu expansion, cursor
  positioning, DPI/Retina, click-outside dismissal, menu item action dispatch,
  Explorer/menu bar recovery, and shutdown cleanup.

## Replacement Boundary

The only replacement points are `crates/bongocat-platform/src/system_menu_native.rs` and
the overlay's `HasWindowHandle` implementation. When upgrading `muda`/`tray-icon`, the
shared menu root, menu item parent relationships, destruction order, the single
`MenuEvent` receiver, Windows GUID/tooltip defects, main-thread constraint, macOS `NSView`
lifetime and real-machine menu hierarchy on both platforms must be verified again; do not
fall back to the overlay owning the menu or leak third-party types into runtime/UI.
