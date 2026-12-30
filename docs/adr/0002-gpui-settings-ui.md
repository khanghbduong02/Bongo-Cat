# ADR-0002: GPUI for Settings UI

Status: Accepted, pending Phase 0 validation
Date: 2026-08-28

## Context

BongoCat needs a themeable Rust settings interface that spans Windows/macOS and supports complex forms and model management. The settings UI is not the real-time Live2D rendering surface.

## Decision

Use GPUI to build the settings, model management, shortcuts, permissions, updates and diagnostics interfaces. The first spike pins `gpui = "=0.2.2"` and commits `Cargo.lock`.

A GPUI `Entity` owns only temporary view state. Runtime configuration and business state are accessed through a strongly typed command/snapshot boundary.

## Consequences

- The project maintains one settings UI and design system.
- It does not depend on Zed application-internal UI crates or GPUI renderer private interfaces.
- GPUI upgrades must be verified independently and must not follow upstream without constraints.
- After the GPUI settings window closes, input, animation and the overlay must keep running; an ordinary close of the settings or update window destroys the current GPUI window, and the next open recreates it.
- The settings window sidebar's current page is remembered by a process-local `SettingsNavigationMemory` held by the app coordinator and restored when the window is rebuilt; this UI state is not written to configuration, and the app returns to Appearance after a restart.
- GPUI 0.2.2's Windows `WM_DESTROY` callback synchronously re-enters an already-borrowed `AsyncApp`; an explicit Quit must first complete shutdown/join of all BongoCat owners, after which the platform adapter skips the defective final GPUI destruction. Ordinary settings/update window destruction still must be verified through native smoke on both platforms, and process exit must not replace or prematurely truncate business shutdown.

## Verification

Phase 0 verifies fonts, Chinese input methods, focus, keyboard navigation, accessibility, DPI/Retina, window destruction/rebuild, sidebar page memory, background lifecycle and shutdown on both platforms.

Historical evidence (2026-08-31): Windows CI run `33328391234`, job `99302481796` proves that a real `WM_DESTROY` after keeping the window open still ends in a `0xC0000409` fast-fail; a concurrent check confirmed that the `main` close callback in Zed commit `399258feeaf90ad8a3a208c99221ee87b6452f38` still performs a synchronous `handle.update`. This evidence scopes the compatibility measure above and does not lift the gate for eventually restoring normal GPUI destruction.
