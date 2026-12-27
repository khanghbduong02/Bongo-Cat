# ADR-0104: Clear the active picture kit from settings

## Status

Accepted (2026-12-27).

## Context

ADR-0102 lets a user import a picture kit and ADR-0103 draws that kit in the
model window instead of the Live2D model. A kit stays active for the session
once imported, so the only way back to the Live2D model was to restart the app.
The settings page also had no way to tell the overlay to drop a picture without
replacing it with another import.

## Decision

- `KitSession::clear()` removes the active kit and moves the preview revision
  when a kit was active. Clearing an empty session is a no-op that reports
  `Applied { changed: false }`, so a repeated click and a session with no kit
  need no error path and no new error code. After a clear, `active_kit()` and
  `snapshot()` return `None`, and preview input commands are refused with
  `KitUnavailable` as before any import.
- `Application::clear_kit()` delegates to the session and publishes
  `active_kit()` (which is `None`) into the shared `PictureKitHandle` only when
  the clear applied. The overlay already returns to Live2D when the handle is
  empty: `PictureRenderer::update(None, ...)` drops its cached frame, the
  renderer removes its picture texture and draws the live model again, and the
  session resizes the window back to the model canvas aspect. No overlay code
  changes are needed.
- `bongocat-ui-protocol` adds `SettingsCommand::ClearKit { reply }` and the
  matching async and blocking `SettingsClient::clear_kit` methods. Like import
  and preview input, the command is session-only: it checks no configuration
  revision and writes no file. The worker applies the command outcome with
  operation `kit_clear`.
- The Picture kits page shows a Clear kit button beside the two import buttons
  while a kit is loaded, and the loaded summary says the kit is shown in the
  model window and clearing returns to the Live2D model. The kit buttons and the
  test box are disabled while an import or clear is in flight; a preview change
  that was waiting for an in-flight preview reply is dropped when the clear
  starts so no preview command is sent after the clear. A successful clear
  applies the empty snapshot, drops the local test box and decoded preview
  image, and returns the page to the empty state. A failed clear keeps the kit
  and reports the error through the global error notification.
- Kit state stays session-only. Clearing writes nothing to disk, and the clear
  button is not offered while no kit is loaded.

## Consequences

- A user returns to the Live2D model without restarting the app, and can import
  a kit again afterwards.
- The clear path is covered at the session level, the settings worker and
  overlay handle level, the protocol command level, the Windows overlay session
  (handle cleared back to the model canvas and Live2D frame), and the UI page
  level.
- Not covered: persistence or restore of a selected kit, a saved kit
  collection, or a confirmation dialog. Clearing is reversible by importing a
  kit again.
